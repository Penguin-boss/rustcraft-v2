use bytes::Bytes;
use freya::prelude::*;
use uuid::Uuid;

use crate::AppAssets;

/// Skins come from Ely.by's skin system, keyed by the profile UUID.
///
/// The model (classic/slim) is not needed for the head renderer, and asking the
/// skin system for it would add a second request per avatar; a slim skin still
/// composites correctly for the face.
pub fn use_player_skin(uuid: String) -> (Bytes, bool) {
    let skin_url = Uuid::try_parse(&uuid)
        .ok()
        .map(oneclient_auth::skin_url);

    let skin_query = super::use_cached_image(skin_url.clone(), 256);

    let steve = use_memo(|| AppAssets::get_bytes("steve.png").unwrap_or_default());
    let alex = use_memo(|| AppAssets::get_bytes("alex.png").unwrap_or_default());

    let default_slim = (java_string_hash(&uuid) & 1) == 1;

    match crate::hooks::loaded_image(skin_url.as_deref(), &skin_query) {
        Some((_, bytes)) => (bytes, false),
        None if default_slim => (alex.read().clone(), true),
        None => (steve.read().clone(), false),
    }
}

fn java_string_hash(s: &str) -> i32 {
    let mut h: i32 = 0;
    for c in s.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(c as i32);
    }
    h
}
