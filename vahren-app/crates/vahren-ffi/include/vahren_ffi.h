#ifndef VAHREN_FFI_H
#define VAHREN_FFI_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct VahrenHandle VahrenHandle;

/* Opens or creates a Vahren SQLite sanctuary at UTF-8 `db_path`. Returns NULL on error. */
VahrenHandle *vahren_open(const char *db_path);

/* Locks (zeroizing in-RAM keys) and frees `handle`. Safe to pass NULL. */
void vahren_close(VahrenHandle *handle);

/* Returns JSON envelope `{"ok": true, "data": ...}` or `{"ok": false, "error": "..."}`.
   Caller MUST free every returned non-NULL string via `vahren_free_string`. */
char *vahren_status_json(VahrenHandle *handle);
char *vahren_create_sanctuary_json(VahrenHandle *handle, const char *real_passphrase, const char *decoy_passphrase_nullable);
char *vahren_unlock_json(VahrenHandle *handle, const char *passphrase);
char *vahren_lock_json(VahrenHandle *handle);
char *vahren_list_chamber_json(VahrenHandle *handle, const char *chamber);
char *vahren_save_entry_json(
    VahrenHandle *handle,
    const char *chamber,
    const char *existing_id_nullable,
    const char *title,
    const char *body,
    const char *tags_csv_nullable
);

/* Deterministically merges a JSON array of `SyncDelta` objects via `vahren-sync`'s
   zero-data-loss fork-preserving merger and returns materialized entries JSON. */
char *vahren_merge_sync_deltas_json(const char *deltas_json);

/* Frees a UTF-8 JSON string allocated by any `vahren_*_json` function. */
void vahren_free_string(char *ptr);

#ifdef __cplusplus
}
#endif

#endif /* VAHREN_FFI_H */
