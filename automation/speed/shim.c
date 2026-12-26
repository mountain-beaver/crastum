// Preloaded into the desktop program by window.py: adds the probe script ($PERF_JS) and its
// message handler to the app's own web view, so a release build is measured as it is.
#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdio.h>
#include <stdlib.h>

typedef void *P;
#define SYMBOL(ret, name, ...) static ret (*name)(__VA_ARGS__)
#define LOAD(name) *(void **)&name = dlsym(RTLD_DEFAULT, #name)

SYMBOL(P, webkit_web_view_get_user_content_manager, P);
SYMBOL(int, webkit_user_content_manager_register_script_message_handler, P, const char *);
SYMBOL(P, webkit_user_script_new, const char *, int, int, P, P);
SYMBOL(void, webkit_user_content_manager_add_script, P, P);
SYMBOL(P, webkit_javascript_result_get_js_value, P);
SYMBOL(char *, jsc_value_to_string, P);
SYMBOL(unsigned long, g_signal_connect_data, P, const char *, P, P, P, int);

static void message(P manager, P result, P data) {
  FILE *log = fopen(getenv("PERF_OUT"), "a");
  if (!log) return;
  fprintf(log, "%s\n", jsc_value_to_string(webkit_javascript_result_get_js_value(result)));
  fclose(log);
}

static void hook(P view) {
  static int done;
  if (done || !getenv("PERF_JS")) return;
  done = 1;
  LOAD(webkit_web_view_get_user_content_manager);
  LOAD(webkit_user_content_manager_register_script_message_handler);
  LOAD(webkit_user_script_new);
  LOAD(webkit_user_content_manager_add_script);
  LOAD(webkit_javascript_result_get_js_value);
  LOAD(jsc_value_to_string);
  LOAD(g_signal_connect_data);
  FILE *file = fopen(getenv("PERF_JS"), "r");
  if (!file) return;
  static char script[1 << 20];
  size_t length = fread(script, 1, sizeof script - 1, file);
  script[length] = 0;
  fclose(file);
  P manager = webkit_web_view_get_user_content_manager(view);
  webkit_user_content_manager_register_script_message_handler(manager, "perf");
  g_signal_connect_data(manager, "script-message-received::perf", (P)message, 0, 0, 0);
  webkit_user_content_manager_add_script(manager, webkit_user_script_new(script, 0, 0, 0, 0));
}

void webkit_web_view_load_uri(P view, const char *uri) {
  static void (*real)(P, const char *);
  if (!real) *(void **)&real = dlsym(RTLD_NEXT, "webkit_web_view_load_uri");
  hook(view);
  real(view, uri);
}

void webkit_web_view_load_request(P view, P request) {
  static void (*real)(P, P);
  if (!real) *(void **)&real = dlsym(RTLD_NEXT, "webkit_web_view_load_request");
  hook(view);
  real(view, request);
}
