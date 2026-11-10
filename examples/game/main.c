#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#ifdef _WIN32
#include <malloc.h>
#include <windows.h>
#else
#include <unistd.h>
#endif

#include "nanocode.h"

#define SESSION "01900000-0000-7000-8000-000000000001"
#define FRAME_NS 16666667
#define MESSAGES_PER_FRAME 8

typedef struct Game {
  NanocodeHandle *agent;
  int enemies;
  int opened;
  int finished;
  int failed;
} Game;

static atomic_size_t live_bytes, peak_bytes, allocations;

static void *allocate(void *context, size_t size, size_t alignment) {
  (void)context;
  size_t live = atomic_fetch_add(&live_bytes, size) + size;
  size_t peak = atomic_load(&peak_bytes);
  while (live > peak && !atomic_compare_exchange_weak(&peak_bytes, &peak, live)) {}
  atomic_fetch_add(&allocations, 1);
#ifdef _WIN32
  return _aligned_malloc(size, alignment);
#else
  void *pointer = NULL;
  if (alignment < sizeof(void *)) alignment = sizeof(void *);
  return posix_memalign(&pointer, alignment, size) == 0 ? pointer : NULL;
#endif
}

static void release(void *context, void *pointer, size_t size, size_t alignment) {
  (void)context;
  (void)alignment;
  atomic_fetch_sub(&live_bytes, size);
#ifdef _WIN32
  _aligned_free(pointer);
#else
  free(pointer);
#endif
}

static uint64_t now_ns(void) {
#ifdef _WIN32
  LARGE_INTEGER ticks, frequency;
  QueryPerformanceCounter(&ticks);
  QueryPerformanceFrequency(&frequency);
  return (uint64_t)((double)ticks.QuadPart * 1e9 / (double)frequency.QuadPart);
#else
  struct timespec time;
  clock_gettime(CLOCK_MONOTONIC, &time);
  return (uint64_t)time.tv_sec * 1000000000u + (uint64_t)time.tv_nsec;
#endif
}

static void sleep_ns(uint64_t duration) {
#ifdef _WIN32
  Sleep((DWORD)(duration / 1000000u));
#else
  usleep((useconds_t)(duration / 1000u));
#endif
}

static void command(Game *game, const char *json) {
  nanocode_send(game->agent, (const uint8_t *)json, strlen(json));
}

static void receive(void *context, const uint8_t *data, size_t length) {
  Game *game = context;
  char *message = malloc(length + 1);
  memcpy(message, data, length);
  message[length] = 0;
  unsigned long long call;
  const char *asked = strstr(message, "{\"call\":{");
  const char *id = asked ? strstr(asked, "\"id\":") : NULL;
  if (id && sscanf(id, "\"id\":%llu", &call) == 1) {
    char reply[256];
    int count = 0;
    const char *wanted = strstr(message, "\"count\":");
    if (strstr(message, "\"name\":\"spawn_enemy\"") && wanted && sscanf(wanted, "\"count\":%d", &count) == 1) {
      game->enemies += count;
      printf("[game] the agent spawned %d enemies, %d on the field\n", count, game->enemies);
      snprintf(reply, sizeof reply, "{\"command\":{\"reply\":{\"id\":%llu,\"ok\":{\"enemies\":%d}}}}", call, game->enemies);
    } else {
      snprintf(reply, sizeof reply, "{\"command\":{\"reply\":{\"id\":%llu,\"error\":\"this game does not answer that call\"}}}", call);
    }
    command(game, reply);
  }
  if (strstr(message, "{\"reply\":1,")) {
    if (strstr(message, "\"error\"")) { printf("[open] %s\n", message); game->failed = 1; }
    game->opened = 1;
  }
  if (strstr(message, "\"fatal\"") || strstr(message, "{\"reply\":2,\"error\"")) { printf("[error] %s\n", message); game->failed = 1; }
  if (strstr(message, "\"waiting\":")) printf("[agent] the model did not answer, the turn waits\n");
  if (strstr(message, "\"turn\":{") && (strstr(message, "\"status\":\"completed\"") || strstr(message, "\"status\":\"failed\""))) {
    if (!strstr(message, "\"status\":\"completed\"")) game->failed = 1;
    const char *said = strstr(message, "\"message\":\"");
    if (said) printf("[agent] %.*s\n", (int)strcspn(said + 11, "\""), said + 11);
    game->finished = 1;
  }
  free(message);
}

int main(int argc, char **argv) {
  if (argc < 3) {
    fprintf(stderr, "usage: %s ENDPOINT DATA_DIR [API_KEY]\n", argv[0]);
    return 2;
  }
  NanocodeAllocator allocator = {NULL, allocate, NULL, release};
  if (!nanocode_set_allocator(&allocator)) return 1;
  Game game = {0};
  char json[4096];
  snprintf(json, sizeof json,
           "{\"data_dir\":\"%s\",\"poll\":true,\"threads\":1,\"blocking_threads\":1,"
           "\"sqlite_readers\":0,\"sqlite_cache_bytes\":4194304,\"sqlite_mmap_bytes\":0}",
           argv[2]);
  game.agent = nanocode_start((const uint8_t *)json, strlen(json), receive, &game);
  if (!game.agent) return 1;
  snprintf(json, sizeof json,
           "{\"id\":1,\"command\":{\"open\":{\"session_id\":\"" SESSION "\",\"provider\":\"claude\",\"model\":\"claude-haiku-5-5\","
           "\"endpoint\":\"%s\",\"auth\":{\"api_key\":\"%s\"},\"subagents\":false,"
           "\"instructions\":\"You direct the enemies of a small arena game.\","
           "\"tools\":[{\"name\":\"spawn_enemy\",\"description\":\"Spawns enemies on the field.\",\"parameters\":{\"type\":\"object\","
           "\"properties\":{\"kind\":{\"type\":\"string\"},\"count\":{\"type\":\"integer\"}},\"required\":[\"kind\",\"count\"]}}]}}}",
           argv[1], argc > 3 ? argv[3] : "test");
  command(&game, json);
  int submitted = 0, frames = 0;
  uint64_t slowest = 0, polling = 0;
  while (!game.finished && !game.failed) {
    uint64_t frame = now_ns();
    nanocode_poll(game.agent, MESSAGES_PER_FRAME);
    uint64_t polled = now_ns() - frame;
    polling += polled;
    if (polled > slowest) slowest = polled;
    if (game.opened && !submitted && !game.failed) {
      command(&game, "{\"id\":2,\"command\":{\"submit\":{\"session\":\"" SESSION "\",\"request_id\":\"wave-1\",\"prompt\":\"Start the first wave.\"}}}");
      submitted = 1;
    }
    frames++;
    uint64_t spent = now_ns() - frame;
    if (spent < FRAME_NS) sleep_ns(FRAME_NS - spent);
  }
  nanocode_stop(game.agent);
  printf("[game] %d frames, %d enemies, poll took %.1f us a frame on average and %.1f us at most\n", frames, game.enemies,
         frames ? (double)polling / frames / 1000.0 : 0.0, (double)slowest / 1000.0);
  printf("[game] %zu allocations through the game's allocator, %zu bytes at the peak, %zu bytes still held\n",
         atomic_load(&allocations), atomic_load(&peak_bytes), atomic_load(&live_bytes));
  return game.failed;
}
