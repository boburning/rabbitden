#include "rc_api_user.h"

#include <string.h>

static void clear_request(rc_api_request_t* request) {
  /* The encoder can leave copies in older chunks when it expands its buffer. */
  rc_buffer_chunk_t* chunk = &request->buffer.chunk;
  while (chunk) {
    volatile uint8_t* byte = chunk->start;
    while (byte != chunk->end)
      *byte++ = 0;
    chunk = chunk->next;
  }
  rc_api_destroy_request(request);
}

size_t rabbitden_encode_retroarch_login(const char* username, const char* password,
                                       unsigned char* body, size_t capacity) {
  rc_api_request_t request = {0};
  rc_api_login_request_t login = {0};
  size_t length = 0;
  login.username = username;
  login.password = password;
  if (rc_api_init_login_request(&request, &login) == RC_OK && request.post_data) {
    const size_t data_length = strlen(request.post_data);
    if (data_length <= capacity) {
      memcpy(body, request.post_data, data_length);
      length = data_length;
    }
  }
  clear_request(&request);
  return length;
}
