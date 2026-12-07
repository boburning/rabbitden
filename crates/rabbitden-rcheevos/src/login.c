/* SPDX-License-Identifier: GPL-3.0-or-later */
#include "rc_api_user.h"
#include "rc_error.h"
#include <string.h>

/* rcheevos keeps request and response text in rc_buffer chunks. Clear every
 * chunk before it is released so the password and token do not remain in
 * freed memory owned by this library. */
static void wipe_buffer(rc_buffer_t* buffer)
{
    rc_buffer_chunk_t* chunk;
    for (chunk = &buffer->chunk; chunk != NULL; chunk = chunk->next) {
        volatile uint8_t* byte = chunk->start;
        while (byte < chunk->end)
            *byte++ = 0;
    }
}

static int copy_text(const char* text, char* output, size_t capacity)
{
    size_t length;
    if (text == NULL) {
        output[0] = '\0';
        return RC_OK;
    }
    length = strlen(text);
    if (length >= capacity)
        return RC_INSUFFICIENT_BUFFER;
    memcpy(output, text, length + 1);
    return RC_OK;
}

int rabbitden_login_request(
    const char* username,
    const char* password,
    char* url,
    size_t url_capacity,
    char* post_data,
    size_t post_capacity,
    char* content_type,
    size_t content_type_capacity)
{
    rc_api_login_request_t parameters;
    rc_api_request_t request;
    int result;

    memset(&parameters, 0, sizeof(parameters));
    parameters.username = username;
    parameters.password = password;
    memset(&request, 0, sizeof(request));

    result = rc_api_init_login_request(&request, &parameters);
    if (result == RC_OK && request.post_data == NULL)
        result = RC_INVALID_STATE;
    if (result == RC_OK)
        result = copy_text(request.url, url, url_capacity);
    if (result == RC_OK)
        result = copy_text(request.post_data, post_data, post_capacity);
    if (result == RC_OK)
        result = copy_text(request.content_type, content_type, content_type_capacity);

    wipe_buffer(&request.buffer);
    rc_api_destroy_request(&request);
    return result;
}

int rabbitden_login_response(
    const char* body,
    size_t body_length,
    int http_status,
    int* succeeded,
    char* user,
    size_t user_capacity,
    char* token,
    size_t token_capacity,
    char* code,
    size_t code_capacity,
    char* message,
    size_t message_capacity)
{
    rc_api_server_response_t server_response;
    rc_api_login_response_t response;
    int result;

    memset(&server_response, 0, sizeof(server_response));
    server_response.body = body;
    server_response.body_length = body_length;
    server_response.http_status_code = http_status;

    result = rc_api_process_login_server_response(&response, &server_response);
    *succeeded = response.response.succeeded;
    user[0] = token[0] = code[0] = message[0] = '\0';
    if (result == RC_OK && response.response.succeeded) {
        result = copy_text(response.username, user, user_capacity);
        if (result == RC_OK)
            result = copy_text(response.api_token, token, token_capacity);
    }
    else {
        /* An oversized server message stays empty; the result code is kept. */
        int copied = copy_text(response.response.error_code, code, code_capacity);
        if (copied == RC_OK)
            copied = copy_text(response.response.error_message, message, message_capacity);
        if (copied != RC_OK && result == RC_OK)
            result = copied;
    }

    wipe_buffer(&response.response.buffer);
    rc_api_destroy_login_response(&response);
    return result;
}
