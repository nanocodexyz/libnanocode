#ifndef NANOCODE_H
#define NANOCODE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct NanocodeHandle NanocodeHandle;

typedef void (*NanocodeCallback)(void *context, const uint8_t *data, size_t length);

typedef struct NanocodeAllocator {
  void *context;
  void *(*allocate)(void *context, size_t size, size_t alignment);
  void *(*reallocate)(void *context, void *pointer, size_t old_size, size_t new_size, size_t alignment);
  void (*release)(void *context, void *pointer, size_t size, size_t alignment);
} NanocodeAllocator;

bool nanocode_set_allocator(const NanocodeAllocator *allocator);

NanocodeHandle *nanocode_start(const uint8_t *config, size_t length, NanocodeCallback callback, void *context);

void nanocode_send(NanocodeHandle *handle, const uint8_t *data, size_t length);

size_t nanocode_poll(NanocodeHandle *handle, size_t limit);

void nanocode_stop(NanocodeHandle *handle);

#ifdef __cplusplus
}
#endif

#endif
