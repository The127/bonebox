// The functions of crates/ffi. Its documentation has the details.
#pragma once

#include <stdbool.h>

typedef struct App App;

App *_Nullable bonebox_open(const char *_Nonnull library, char *_Nullable *_Nonnull problem);
void bonebox_free(App *_Nullable app);
char *_Nullable bonebox_allow_ai_tools(App *_Nonnull app, bool allow);
char *_Nullable bonebox_execute(App *_Nonnull app, const char *_Nonnull command);
char *_Nonnull bonebox_status(const App *_Nonnull app);
char *_Nonnull bonebox_song(const App *_Nonnull app);
char *_Nonnull bonebox_notes(const App *_Nonnull app);
void bonebox_free_text(char *_Nullable text);
