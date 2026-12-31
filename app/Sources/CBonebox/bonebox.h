// The functions of crates/ffi. Its documentation has the details.
#pragma once

typedef struct Studio Studio;

Studio *_Nullable bonebox_open(const char *_Nonnull library, char *_Nullable *_Nonnull problem);
void bonebox_free(Studio *_Nullable studio);
char *_Nullable bonebox_execute(Studio *_Nonnull studio, const char *_Nonnull command);
char *_Nonnull bonebox_status(Studio *_Nonnull studio);
char *_Nonnull bonebox_song(const Studio *_Nonnull studio);
char *_Nonnull bonebox_notes(const Studio *_Nonnull studio);
void bonebox_free_text(char *_Nullable text);
