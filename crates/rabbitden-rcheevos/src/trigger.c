#include "rcheevos/rc_internal.h"
#include "rcheevos/rc_validate.h"

#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

enum {
    RABBITDEN_TRIGGER_VALID = 0,
    RABBITDEN_TRIGGER_SYNTAX_ERROR = 1,
    RABBITDEN_TRIGGER_FINDING = 2,
    RABBITDEN_TRIGGER_UNAVAILABLE = 3
};

int rabbitden_validate_trigger(const char *definition, char *message, size_t capacity) {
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
    int status = RABBITDEN_TRIGGER_UNAVAILABLE;
    if (trigger) {
        status = rc_validate_trigger(trigger, message, capacity, UINT32_MAX)
            ? RABBITDEN_TRIGGER_VALID : RABBITDEN_TRIGGER_FINDING;
    }
    free(storage);
    return status;
}
