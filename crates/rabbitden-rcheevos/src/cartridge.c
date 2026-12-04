/* SPDX-License-Identifier: GPL-3.0-or-later */
#include "rc_hash.h"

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

int rabbitden_hash_nintendo64(const uint8_t* bytes, size_t length, uint8_t hash[33])
{
    return hash_rom(bytes, length, hash, RC_CONSOLE_NINTENDO_64);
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
