#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifdef _WIN32
#include <windows.h>
#else
#include <unistd.h>
#endif

#include "nanocode.h"

#define SESSION "01900000-0000-7000-8000-000000000002"

static NanocodeHandle *agent;
static atomic_int opened, finished, failed;

static void command(const char *json) {
  nanocode_send(agent, (const uint8_t *)json, strlen(json));
}

static void receive(void *context, const uint8_t *data, size_t length) {
  (void)context;
  char *message = malloc(length + 1);
  memcpy(message, data, length);
  message[length] = 0;
  unsigned long long call;
  const char *asked = strstr(message, "{\"call\":{");
  const char *id = asked ? strstr(asked, "\"id\":") : NULL;
  if (id && sscanf(id, "\"id\":%llu", &call) == 1) {
    char reply[256];
    if (strstr(message, "\"kind\":\"tool\"")) {
      const char *input = strstr(message, "\"input\":");
      printf("[tool] %.*s\n", input ? (int)strcspn(input + 8, "}") + 1 : 0, input ? input + 8 : "");
      snprintf(reply, sizeof reply, "{\"command\":{\"reply\":{\"id\":%llu,\"ok\":{\"enemies\":3}}}}", call);
    } else {
      snprintf(reply, sizeof reply, "{\"command\":{\"reply\":{\"id\":%llu,\"error\":\"this program does not answer that call\"}}}", call);
    }
    command(reply);
  }
  if (strstr(message, "{\"reply\":1,")) {
    if (strstr(message, "\"error\"")) { printf("[open] %s\n", message); atomic_store(&failed, 1); }
    atomic_store(&opened, 1);
  }
  if (strstr(message, "\"fatal\"") || strstr(message, "{\"reply\":2,\"error\"")) { printf("[error] %s\n", message); atomic_store(&failed, 1); }
  if (strstr(message, "\"waiting\":")) printf("[agent] the model did not answer, the turn waits\n");
  if (strstr(message, "\"turn\":{") && (strstr(message, "\"status\":\"completed\"") || strstr(message, "\"status\":\"failed\""))) {
    if (!strstr(message, "\"status\":\"completed\"")) atomic_store(&failed, 1);
    const char *said = strstr(message, "\"message\":\"");
    if (said) printf("[agent] %.*s\n", (int)strcspn(said + 11, "\""), said + 11);
    atomic_store(&finished, 1);
  }
  free(message);
}

static void until(atomic_int *flag) {
  while (!atomic_load(flag) && !atomic_load(&failed)) {
#ifdef _WIN32
    Sleep(1);
#else
    usleep(1000);
#endif
  }
}

int main(int argc, char **argv) {
  if (argc < 3) {
    fprintf(stderr, "usage: %s ENDPOINT DATA_DIR [API_KEY]\n", argv[0]);
    return 2;
  }
  char json[4096];
  snprintf(json, sizeof json, "{\"data_dir\":\"%s\"}", argv[2]);
  agent = nanocode_start((const uint8_t *)json, strlen(json), receive, NULL);
  if (!agent) return 1;
  snprintf(json, sizeof json,
           "{\"id\":1,\"command\":{\"open\":{\"session_id\":\"" SESSION "\",\"provider\":\"claude\",\"model\":\"claude-haiku-5-5\","
           "\"endpoint\":\"%s\",\"auth\":{\"api_key\":\"%s\"},"
           "\"tools\":[{\"name\":\"spawn_enemy\",\"description\":\"Spawns enemies on the field.\",\"parameters\":{\"type\":\"object\","
           "\"properties\":{\"kind\":{\"type\":\"string\"},\"count\":{\"type\":\"integer\"}},\"required\":[\"kind\",\"count\"]}}]}}}",
           argv[1], argc > 3 ? argv[3] : "test");
  command(json);
  until(&opened);
  if (!atomic_load(&failed)) {
    command("{\"id\":2,\"command\":{\"submit\":{\"session\":\"" SESSION "\",\"request_id\":\"turn-1\",\"prompt\":\"Start the first wave.\"}}}");
    until(&finished);
  }
  nanocode_stop(agent);
  return atomic_load(&failed);
}
