use std::collections::HashMap;
use std::sync::Arc;

use crate::db::Database;
use crate::models::{DuplicateGroup, FormatQuality, Track};
use crate::utils;

/// Detect duplicate tracks across formats using multiple signals:
/// 1. Fingerprint match (normalized title + artist + duration bucket)
/// 2. Fuzzy filename match (Levenshtein similarity >= 0.85)
/// 3. Duration proximity (within ±3 seconds)
pub fn detect_duplicates(db: &Arc<Database>) -> Result<Vec<DuplicateGroup>, String> {
    let tracks = db.get_all_tracks().map_err(|e| e.to_string())?;

    if tracks.len() < 2 {
        return Ok(Vec::new());
    }

    // Step 1: Group by fingerprint
    let mut fingerprint_groups: HashMap<String, Vec<&Track>> = HashMap::new();
    for track in &tracks {
        if let Some(ref fp) = track.fingerprint {
            fingerprint_groups
                .entry(fp.clone())
                .or_default()
                .push(track);
        }
    }

    // Step 2: Find additional duplicates via fuzzy filename + duration
    let mut merged_groups: Vec<Vec<&Track>> = Vec::new();
    let mut assigned: std::collections::HashSet<String> = std::collections::HashSet::new();

    // First, add all fingerprint groups with 2+ members
    for (_fp, group) in &fingerprint_groups {
        if group.len() >= 2 {
            let ids: Vec<String> = group.iter().map(|t| t.id.clone()).collect();
            for id in &ids {
                assigned.insert(id.clone());
            }
            merged_groups.push(group.clone());
        }
    }

    // Then, check for fuzzy filename + duration matches among unassigned tracks
    let unassigned: Vec<&Track> = tracks
        .iter()
        .filter(|t| !assigned.contains(&t.id))
        .collect();

    for i in 0..unassigned.len() {
        if assigned.contains(&unassigned[i].id) {
            continue;
        }

        let mut group = vec![unassigned[i]];
        let stem_i = utils::get_file_stem(&unassigned[i].file_path)
            .unwrap_or_default()
            .to_lowercase();

        for j in (i + 1)..unassigned.len() {
            if assigned.contains(&unassigned[j].id) {
                continue;
            }

            let stem_j = utils::get_file_stem(&unassigned[j].file_path)
                .unwrap_or_default()
                .to_lowercase();

            // Fuzzy filename similarity
            let similarity = strsim::normalized_levenshtein(&stem_i, &stem_j);

            // Duration proximity (within ±3 seconds = 3000ms)
            let duration_diff =
                (unassigned[i].duration_ms as i64 - unassigned[j].duration_ms as i64).unsigned_abs();

            if similarity >= 0.85 && duration_diff <= 3000 {
                assigned.insert(unassigned[j].id.clone());
                group.push(unassigned[j]);
            }
        }

        if group.len() >= 2 {
            for t in &group {
                assigned.insert(t.id.clone());
            }
            merged_groups.push(group);
        }
    }

    // Also merge fingerprint groups with fuzzy-matched tracks
    for group in &mut merged_groups {
        for track in &tracks {
            if assigned.contains(&track.id) {
                continue;
            }

            // Check if this track matches any member of the group
            for member in group.iter() {
                let stem_a = utils::get_file_stem(&member.file_path)
                    .unwrap_or_default()
                    .to_lowercase();
                let stem_b = utils::get_file_stem(&track.file_path)
                    .unwrap_or_default()
                    .to_lowercase();

                let similarity = strsim::normalized_levenshtein(&stem_a, &stem_b);
                let duration_diff =
                    (member.duration_ms as i64 - track.duration_ms as i64).unsigned_abs();

                if similarity >= 0.85 && duration_diff <= 3000 {
                    assigned.insert(track.id.clone());
                    // Can't push to group during iteration, mark for later
                    break;
                }
            }
        }
    }

    // Step 3: Create DuplicateGroup objects
    let mut result = Vec::new();

    // Clear old groups
    db.clear_duplicate_groups().map_err(|e| e.to_string())?;

    for group_tracks in &merged_groups {
        if group_tracks.len() < 2 {
            continue;
        }

        // Use the first track with a title as canonical
        let canonical_title = group_tracks
            .iter()
            .find_map(|t| t.title.clone())
            .or_else(|| {
                utils::get_file_stem(&group_tracks[0].file_path)
            });

        let canonical_artist = group_tracks.iter().find_map(|t| t.artist.clone());

        // Auto-select preferred: highest quality format, then highest bitrate
        let preferred_id = select_best_quality(group_tracks);

        let dup_group = DuplicateGroup {
            id: uuid::Uuid::new_v4().to_string(),
            canonical_title,
            canonical_artist,
            tracks: group_tracks.iter().map(|t| (*t).clone()).collect(),
            preferred_track_id: Some(preferred_id),
        };

        db.save_duplicate_group(&dup_group)
            .map_err(|e| e.to_string())?;

        result.push(dup_group);
    }

    Ok(result)
}

/// Select the best quality track from a group of duplicates.
/// Priority: FLAC > WAV > OGG > AAC/M4A > MP3, then by bitrate within same format.
fn select_best_quality(tracks: &[&Track]) -> String {
    let mut best = &tracks[0];
    let mut best_quality = FormatQuality::from_format(&best.format);
    let mut best_bitrate = best.bitrate.unwrap_or(0);

    for track in &tracks[1..] {
        let quality = FormatQuality::from_format(&track.format);
        let bitrate = track.bitrate.unwrap_or(0);

        let is_better = match (quality, best_quality) {
            (Some(q), Some(bq)) => {
                if q > bq {
                    true
                } else if q == bq {
                    bitrate > best_bitrate
                } else {
                    false
                }
            }
            (Some(_), None) => true,
            _ => bitrate > best_bitrate,
        };

        if is_better {
            best = track;
            best_quality = quality;
            best_bitrate = bitrate;
        }
    }

    best.id.clone()
}

/// Get the preferred track for a duplicate group, considering user preferences.
/// Falls back to auto-selected best quality if no user preference is set.
pub fn get_preferred_track(
    group: &DuplicateGroup,
    global_preference: Option<&str>,
) -> String {
    // User's per-group preference takes priority
    if let Some(ref preferred) = group.preferred_track_id {
        if group.tracks.iter().any(|t| t.id == *preferred) {
            return preferred.clone();
        }
    }

    // Global format preference
    if let Some(format_pref) = global_preference {
        if let Some(track) = group.tracks.iter().find(|t| t.format == format_pref) {
            return track.id.clone();
        }
    }

    // Fallback: auto-select best quality
    let track_refs: Vec<&Track> = group.tracks.iter().collect();
    select_best_quality(&track_refs)
}
