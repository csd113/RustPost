# Runtime data paths

Without options, RustPost uses `rustpost-data/` beside the executable. An absolute `--data-dir` selects that directory, and a relative one resolves from the command's working directory. Docker passes `--data-dir /data`. By default the settings file is `settings.toml` inside the data root. Use `--config /path/to/settings.toml` to select a file independently. A relative `--config` also resolves from the working directory. Changing the settings file alone does not move any runtime data.

| Path under the data root | Purpose |
| --- | --- |
| `db/rustpost.sqlite3` | SQLite database. Its `-wal` and `-shm` sidecars, when present, belong with it. |
| `uploads/originals/` | Original and fallback uploads, including files uploaded as WebM or WebP. |
| `uploads/images/`, `uploads/videos/` | Generated WebP images and WebM videos. |
| `uploads/thumbs/` | Generated WebP profile-picture thumbnails for compact avatars. No video posters are generated. |
| `tor/onion-service/state/` | Private Arti state and keystore for the onion service. |
| `tor/cache/` | Arti cache, separate from identity state. `tor.data_dir` changes the relative Tor root for both paths. |
| `assets/`, `logs/` | Instance assets such as the favicon, and operational logs. |
| `tmp/`, `tmp/uploads/` | Scratch space and upload staging. Keep upload staging and the upload directories on the same filesystem for renames that publish files. |
| `state/media-deletion/` | Durable account media-deletion journals, created on demand. Recovery also checks legacy journals directly under `tmp/`. |
| `settings.toml` and root coordination locks | Settings and per-instance process coordination. Do not remove a lock to bypass a live owner. |

Upload directories describe purpose, not an exclusive codec. The served prefixes remain `/uploads/originals/`, `/uploads/images/`, `/uploads/videos/`, and `/uploads/thumbs/`. Do not rename, split by codec, or restructure those directories or URLs. Tor state and the deletion journals are not served under those mounts.

## A new root versus moving an existing instance

Pointing RustPost at a new empty directory creates a separate instance. It does not carry over accounts, posts, files, settings, or the onion identity. Changing `tor.data_dir` or the onion service name does not copy the existing keys. Keep those values and private state intact to keep the same onion identity.

To move an existing instance without changing stored paths, keep the absolute data path visible to RustPost, for example by mounting a moved Docker volume at the same in-container `/data`. Stop RustPost and any other processes using that instance before moving its storage. Preserve directory roles, ownership and permissions, and account for an independently configured settings file. Do not move a live SQLite file or separate it from any accompanying sidecars. If manually relocating a legacy root-level SQLite layout, stop all instance processes, check that the destination has no conflicting database or sidecars, and move the database and any corresponding WAL and SHM coherently. Do not mix files from two layouts. This change adds no SQLite relocation.

Changing the absolute path of an existing instance needs an explicit migration that accounts for persisted media and journal paths. A raw directory copy and a new `--data-dir` are not enough. Use the supported [instance relocation guidance](operator-guide.md#backup-and-restore) for a different path and preserve the configured Tor state separately as appropriate. Verify settings, login, existing media, and the onion identity if used before returning the instance to service.

## Media-deletion records and rollback

A new scrub writes its journal under `state/media-deletion/` before committing the database transaction. Both journal locations are read during startup maintenance and subsequent passes. Existing journal names, file contents, upload paths and retry behavior are unchanged, and old journals are processed in place. Malformed journals and incomplete cleanup are retained for review.

Before rolling back to a build that only scans `tmp/`, stop the instance. Drain pending journals successfully with a build that understands both paths, or, with the data root unchanged and the instance stopped, transfer pending journal files verbatim into `tmp/` without overwriting a file. Keep any conflicts or malformed records for review. Do not move other runtime files as part of this journal transition.
