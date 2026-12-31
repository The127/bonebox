// The functions of crates/ffi. Its documentation has the details.
#pragma once

typedef struct Studio Studio;

Studio *_Nonnull bonebox_new(void);
void bonebox_free(Studio *_Nullable studio);
char *_Nullable bonebox_execute(Studio *_Nonnull studio, const char *_Nonnull command);
char *_Nonnull bonebox_status(Studio *_Nonnull studio);
void bonebox_free_text(char *_Nullable text);
