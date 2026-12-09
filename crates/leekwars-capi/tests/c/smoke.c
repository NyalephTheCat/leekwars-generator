/* Smoke test of the C ABI: `smoke <game-data.json> <scenario.json> <expected result.json>`.
 * Plays the scenario, compares the result with the expected bytes, replays the record and
 * checks the error paths. Exit code 0 on success. */

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "leekwars.h"

static char *read_file(const char *path) {
  FILE *f = fopen(path, "rb");
  if (!f) return NULL;
  fseek(f, 0, SEEK_END);
  long n = ftell(f);
  fseek(f, 0, SEEK_SET);
  char *text = malloc((size_t)n + 1);
  if (text && fread(text, 1, (size_t)n, f) != (size_t)n) {
    free(text);
    text = NULL;
  }
  if (text) text[n] = '\0';
  fclose(f);
  return text;
}

#define CHECK(cond)                                                       \
  do {                                                                    \
    if (!(cond)) {                                                        \
      fprintf(stderr, "%s:%d: failed: %s (last error: %s)\n", __FILE__,   \
              __LINE__, #cond, lw_last_error());                          \
      return 1;                                                           \
    }                                                                     \
  } while (0)

int main(int argc, char **argv) {
  CHECK(argc == 4);
  char *game_data = read_file(argv[1]);
  char *scenario = read_file(argv[2]);
  char *expected = read_file(argv[3]);
  CHECK(game_data && scenario && expected);

  LwCatalog *catalog = NULL;
  CHECK(lw_catalog_from_json(game_data, &catalog) == LW_STATUS_OK);
  CHECK(catalog != NULL);

  char *result = NULL;
  CHECK(lw_run_fight(catalog, scenario, NULL, &result) == LW_STATUS_OK);
  CHECK(strcmp(result, expected) == 0);
  CHECK(strcmp(lw_last_error(), "") == 0);

  /* Replay the record: the text between "record": and the next field, "fight_ids". */
  const char *start = strstr(result, "\"record\":");
  CHECK(start != NULL);
  start += strlen("\"record\":");
  const char *end = strstr(start, ",\"fight_ids\":");
  CHECK(end != NULL);
  size_t len = (size_t)(end - start);
  char *record = malloc(len + 1);
  memcpy(record, start, len);
  record[len] = '\0';
  char *check = NULL;
  CHECK(lw_replay_check(catalog, record, &check) == LW_STATUS_OK);
  CHECK(strstr(check, "\"ok\":true") != NULL);
  lw_string_free(check);
  free(record);
  lw_string_free(result);

  char *jit = NULL;
  CHECK(lw_run_fight(catalog, scenario, "{\"jit\": true}", &jit) == LW_STATUS_OK);
  CHECK(strcmp(jit, expected) == 0);
  lw_string_free(jit);

  /* Errors. */
  char *none = NULL;
  CHECK(lw_run_fight(catalog, "{\"teams\": []}", NULL, &none) == LW_STATUS_BAD_REQUEST);
  CHECK(none == NULL);
  CHECK(strstr(lw_last_error(), "teams") != NULL);
  CHECK(lw_run_fight(catalog, NULL, NULL, &none) == LW_STATUS_NULL_ARGUMENT);
  CHECK(lw_run_fight(catalog, scenario, "{\"fast\": 1}", &none) == LW_STATUS_BAD_REQUEST);
  LwCatalog *missing = NULL;
  CHECK(lw_catalog_from_snapshot("/nonexistent", &missing) == LW_STATUS_FAILED);
  CHECK(missing == NULL);
  CHECK(strlen(lw_version()) > 0);

  lw_catalog_free(catalog);
  lw_string_free(NULL);
  free(game_data);
  free(scenario);
  free(expected);
  puts("leekwars C ABI smoke test: ok");
  return 0;
}
