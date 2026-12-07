export const officialGuides = [
  {
    id: 'retroachievements',
    title: 'RetroAchievements documentation',
    href: 'https://docs.retroachievements.org/',
    publisher: 'RetroAchievements',
    summary: 'Find account setup, supported emulators, and achievement rules.',
    workspace: 'retroachievements',
  },
  {
    id: 'emulator-support',
    title: 'RetroAchievements emulator support',
    href: 'https://docs.retroachievements.org/general/emulator-support-and-issues.html',
    publisher: 'RetroAchievements',
    summary: 'Look up emulator and core support for your system.',
    workspace: 'emulators',
  },
  {
    id: 'libretro',
    title: 'RetroArch and Libretro documentation',
    href: 'https://docs.libretro.com/',
    publisher: 'Libretro',
    summary: 'Find core support, input settings, and save file guidance.',
    workspace: 'emulators',
  },
] as const;

export type OfficialGuide = (typeof officialGuides)[number];
