/* SPDX-License-Identifier: GPL-3.0-or-later */
#include "rc_hash.h"

int rabbitden_hash_nes(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    rc_hash_iterator_t iterator;
    int result;

    rc_hash_initialize_iterator(&iterator, NULL, bytes, length);
    result = rc_hash_generate((char*)hash, RC_CONSOLE_NINTENDO, &iterator);
    rc_hash_destroy_iterator(&iterator);
    return result;
}
