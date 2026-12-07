#include "rcheevos/rc_internal.h"
#include "rcheevos/rc_validate.h"

#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

enum {
    RABBITDEN_TRIGGER_VALID = 0,
    RABBITDEN_TRIGGER_SYNTAX_ERROR = 1,
    RABBITDEN_TRIGGER_FINDING = 2,
    RABBITDEN_TRIGGER_UNAVAILABLE = 3,
    RABBITDEN_TRIGGER_MISSING_MEMORY = 4
};

struct rabbitden_parsed_trigger {
    void *storage;
    rc_trigger_t *trigger;
};

static int parse_complete_trigger(
    const char *definition, char *message, size_t capacity,
    struct rabbitden_parsed_trigger *parsed
) {
    rc_preparse_state_t preparse;
    const char *cursor = definition;
    rc_init_preparse_state(&preparse);
    rc_trigger_with_memrefs_t *sizing = RC_ALLOC(rc_trigger_with_memrefs_t, &preparse.parse);
    rc_parse_trigger_internal(&sizing->trigger, &cursor, &preparse.parse);
    rc_preparse_alloc_memrefs(NULL, &preparse);
    int bytes = preparse.parse.offset;
    rc_destroy_preparse_state(&preparse);

    if (bytes < 0) {
        snprintf(message, capacity, "%s", rc_error_str(bytes));
        return RABBITDEN_TRIGGER_SYNTAX_ERROR;
    }
    /* The public sizing routine does not report the end of the consumed expression. */
    if (*cursor != '\0') {
        snprintf(message, capacity, "%s", "Unexpected text after the trigger");
        return RABBITDEN_TRIGGER_SYNTAX_ERROR;
    }
    if (bytes == 0 || bytes > 1024 * 1024)
        return RABBITDEN_TRIGGER_UNAVAILABLE;

    void *storage = malloc((size_t)bytes);
    if (!storage)
        return RABBITDEN_TRIGGER_UNAVAILABLE;
    rc_trigger_t *trigger = rc_parse_trigger(storage, definition, NULL, 0);
    if (!trigger) {
        free(storage);
        return RABBITDEN_TRIGGER_UNAVAILABLE;
    }
    parsed->storage = storage;
    parsed->trigger = trigger;
    return RABBITDEN_TRIGGER_VALID;
}

int rabbitden_validate_trigger(const char *definition, char *message, size_t capacity) {
    struct rabbitden_parsed_trigger parsed;
    int status = parse_complete_trigger(definition, message, capacity, &parsed);
    if (status != RABBITDEN_TRIGGER_VALID)
        return status;
    status = rc_validate_trigger(parsed.trigger, message, capacity, UINT32_MAX)
        ? RABBITDEN_TRIGGER_VALID : RABBITDEN_TRIGGER_FINDING;
    free(parsed.storage);
    return status;
}

struct rabbitden_replay_result {
    size_t trigger_frame;
    size_t missing_frame;
    uint32_t address;
    uint32_t width;
};

struct rabbitden_memory_frame {
    const uint8_t *bytes;
    uint32_t start;
    size_t length;
    size_t frame;
    struct rabbitden_replay_result *result;
};

static uint32_t RC_CCONV peek_fixture(uint32_t address, uint32_t width, void *userdata) {
    struct rabbitden_memory_frame *memory = userdata;
    size_t offset = address >= memory->start ? (size_t)(address - memory->start) : SIZE_MAX;
    if (offset > memory->length || width > memory->length - offset || width == 0 || width > 4) {
        if (!memory->result->missing_frame) {
            memory->result->missing_frame = memory->frame;
            memory->result->address = address;
            memory->result->width = width;
        }
        return 0;
    }

    uint32_t value = 0;
    for (uint32_t index = 0; index < width; ++index)
        value |= (uint32_t)memory->bytes[offset + index] << (index * 8);
    return value;
}

int rabbitden_replay_trigger(
    const char *definition, char *message, size_t capacity,
    const uint8_t *frames, size_t frame_length, size_t frame_count,
    uint32_t start, struct rabbitden_replay_result *result
) {
    struct rabbitden_parsed_trigger parsed;
    int status = parse_complete_trigger(definition, message, capacity, &parsed);
    if (status != RABBITDEN_TRIGGER_VALID)
        return status;

    rc_reset_trigger(parsed.trigger);
    struct rabbitden_memory_frame memory = { frames, start, frame_length, 1, result };
    for (size_t index = 0; index < frame_count; ++index) {
        memory.bytes = frames + index * frame_length;
        memory.frame = index + 1;
        int state = rc_evaluate_trigger(parsed.trigger, peek_fixture, &memory, NULL);
        if (result->missing_frame) {
            status = RABBITDEN_TRIGGER_MISSING_MEMORY;
            break;
        }
        if (state == RC_TRIGGER_STATE_TRIGGERED) {
            result->trigger_frame = memory.frame;
            break;
        }
    }
    free(parsed.storage);
    return status;
}
