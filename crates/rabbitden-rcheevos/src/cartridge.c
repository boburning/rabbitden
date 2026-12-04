/* SPDX-License-Identifier: GPL-3.0-or-later */
#include "rc_hash.h"
#include <stdio.h>
#include <string.h>

typedef struct {
    char name[16];
    void* context;
    int (*seek)(void*, uint64_t);
    size_t (*read)(void*, uint8_t*, size_t);
    int failed;
} rabbitden_seekable_input;

static void* RC_CCONV open_seekable_input(const char* path)
{
    /* The synthetic pathname is the initial member of the per-call input. */
    return (void*)path;
}

static void RC_CCONV seek_input(void* handle, int64_t offset, int origin)
{
    rabbitden_seekable_input* input = (rabbitden_seekable_input*)handle;
    if (origin != SEEK_SET || offset < 0 || !input->seek(input->context, (uint64_t)offset))
        input->failed = 1;
}

static size_t RC_CCONV read_input(void* handle, void* buffer, size_t requested)
{
    rabbitden_seekable_input* input = (rabbitden_seekable_input*)handle;
    if (!input->failed)
        return input->read(input->context, (uint8_t*)buffer, requested);
    /* Some upstream reads still hash a region after a failed seek. */
    memset(buffer, 0, requested);
    return 0;
}

static void RC_CCONV close_seekable_input(void* handle)
{
    (void)handle;
}

int rabbitden_hash_nintendo_ds(
    void* context,
    int (*seek)(void*, uint64_t),
    size_t (*read)(void*, uint8_t*, size_t),
    int dsi,
    uint8_t hash[33])
{
    rabbitden_seekable_input input = { "cartridge.nds", context, seek, read, 0 };
    rc_hash_iterator_t iterator;
    int result;

    rc_hash_initialize_iterator(&iterator, NULL, NULL, 0);
    iterator.path = input.name;
    iterator.callbacks.filereader.open = open_seekable_input;
    iterator.callbacks.filereader.seek = seek_input;
    iterator.callbacks.filereader.tell = NULL;
    iterator.callbacks.filereader.read = read_input;
    iterator.callbacks.filereader.close = close_seekable_input;
    result = rc_hash_generate((char*)hash, dsi ? RC_CONSOLE_NINTENDO_DSI : RC_CONSOLE_NINTENDO_DS, &iterator);
    iterator.path = NULL;
    rc_hash_destroy_iterator(&iterator);
    return result && !input.failed;
}

static int hash_rom(const uint8_t* bytes, size_t length, uint8_t hash[33], uint32_t console)
{
    rc_hash_iterator_t iterator;
    int result;

    rc_hash_initialize_iterator(&iterator, NULL, bytes, length);
    result = rc_hash_generate((char*)hash, console, &iterator);
    rc_hash_destroy_iterator(&iterator);
    return result;
}


int rabbitden_hash_nes(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_NINTENDO);
}

int rabbitden_hash_cpc_disk(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_AMSTRAD_PC);
}

int rabbitden_hash_apple2_disk(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_APPLE_II);
}

int rabbitden_hash_pc88_disk(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_PC8800);
}

int rabbitden_hash_famicom_disk(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_FAMICOM_DISK_SYSTEM);
}

int rabbitden_hash_game_boy(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_GAMEBOY);
}

int rabbitden_hash_game_boy_color(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_GAMEBOY_COLOR);
}

int rabbitden_hash_game_boy_advance(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_GAMEBOY_ADVANCE);
}

int rabbitden_hash_snes(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_SUPER_NINTENDO);
}

int rabbitden_hash_mega_drive(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_MEGA_DRIVE);
}

int rabbitden_hash_pc_engine(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_PC_ENGINE);
}

int rabbitden_hash_atari2600(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_ATARI_2600);
}

int rabbitden_hash_atari7800(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_ATARI_7800);
}

int rabbitden_hash_lynx(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_ATARI_LYNX);
}

int rabbitden_hash_virtual_boy(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_VIRTUAL_BOY);
}

int rabbitden_hash_sg1000(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_SG1000);
}

int rabbitden_hash_mega_duck(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_MEGADUCK);
}

int rabbitden_hash_odyssey2(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_MAGNAVOX_ODYSSEY2);
}

int rabbitden_hash_channel_f(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_FAIRCHILD_CHANNEL_F);
}

int rabbitden_hash_intellivision(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_INTELLIVISION);
}

int rabbitden_hash_wasm4(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_WASM4);
}

int rabbitden_hash_arduboy_hex(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_ARDUBOY);
}

typedef struct {
    char path[sizeof("verified.arduboy")];
    const uint8_t* bytes;
    size_t length;
    size_t position;
    int failed;
} rabbitden_buffered_input;

static void RC_CCONV seek_buffered_input(void* handle, int64_t offset, int origin)
{
    rabbitden_buffered_input* input = (rabbitden_buffered_input*)handle;
    if (origin == SEEK_END && offset == 0)
        input->position = input->length;
    else if (origin == SEEK_SET && offset >= 0 && (uint64_t)offset <= input->length)
        input->position = (size_t)offset;
    else
        input->failed = 1;
}

static int64_t RC_CCONV tell_buffered_input(void* handle)
{
    const rabbitden_buffered_input* input = (const rabbitden_buffered_input*)handle;
    return input->failed ? -1 : (int64_t)input->position;
}

static size_t RC_CCONV read_buffered_input(void* handle, void* buffer, size_t requested)
{
    rabbitden_buffered_input* input = (rabbitden_buffered_input*)handle;
    size_t available = input->length - input->position;
    if (input->failed)
        return 0;
    if (requested > available)
        requested = available;
    memcpy(buffer, input->bytes + input->position, requested);
    input->position += requested;
    return requested;
}

static int hash_file_buffer(rabbitden_buffered_input* input, uint32_t console, uint8_t hash[33])
{
    rc_hash_iterator_t iterator;
    int result;

    rc_hash_initialize_iterator(&iterator, NULL, NULL, 0);
    iterator.path = input->path;
    iterator.callbacks.filereader.open = open_seekable_input;
    iterator.callbacks.filereader.seek = seek_buffered_input;
    iterator.callbacks.filereader.tell = tell_buffered_input;
    iterator.callbacks.filereader.read = read_buffered_input;
    iterator.callbacks.filereader.close = close_seekable_input;
    result = rc_hash_generate((char*)hash, console, &iterator);
    iterator.path = NULL;
    rc_hash_destroy_iterator(&iterator);
    return result && !input->failed;
}

int rabbitden_hash_nintendo64(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    /* Per-call callbacks bypass the upstream buffer-to-file adapter's global input. */
    rabbitden_buffered_input input = { "cartridge.n64", bytes, length, 0, 0 };
    return hash_file_buffer(&input, RC_CONSOLE_NINTENDO_64, hash);
}

int rabbitden_hash_arduboy_package(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    rabbitden_buffered_input input = { "verified.arduboy", bytes, length, 0, 0 };
    return hash_file_buffer(&input, RC_CONSOLE_ARDUBOY, hash);
}

int rabbitden_hash_uzebox(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_UZEBOX);
}

int rabbitden_hash_arcadia_2001(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_ARCADIA_2001);
}

int rabbitden_hash_interton_vc4000(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_INTERTON_VC_4000);
}

int rabbitden_hash_elektor_tvc(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_ELEKTOR_TV_GAMES_COMPUTER);
}

int rabbitden_hash_atari_jaguar(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_ATARI_JAGUAR);
}

int rabbitden_hash_supervision(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_SUPERVISION);
}

int rabbitden_hash_pokemon_mini(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_POKEMON_MINI);
}

int rabbitden_hash_msx_media(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_MSX);
}

int rabbitden_hash_neo_geo_cartridge(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_ARCADE);
}

int rabbitden_hash_neo_geo_pocket(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_NEOGEO_POCKET);
}

int rabbitden_hash_vectrex(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_VECTREX);
}

int rabbitden_hash_wonderswan(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_WONDERSWAN);
}

int rabbitden_hash_colecovision(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_COLECOVISION);
}

int rabbitden_hash_master_system(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_MASTER_SYSTEM);
}

int rabbitden_hash_game_gear(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_GAME_GEAR);
}

int rabbitden_hash_sega32x(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_SEGA_32X);
}
