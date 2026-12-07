export const guideTopics = [
  { id: 'playing', label: 'Playing' },
  { id: 'creating', label: 'Creating achievements' },
  { id: 'support', label: 'Support' },
  { id: 'contributing', label: 'Contributing' },
] as const;

export type GuideTopic = (typeof guideTopics)[number]['id'];

export function guideTopicFromSearch(value: unknown) {
  return guideTopics.find(({ id }) => id === value)?.id;
}

type GuideReview = {
  path: string;
  draft?: true;
  source?: { revision: string; date: string };
};

export type OfficialGuide = {
  id: string;
  title: string;
  href: string;
  publisher: 'RetroAchievements' | 'Libretro';
  summary: string;
  topics: readonly GuideTopic[];
  workspace?: 'retroachievements' | 'emulators';
  followUp?: readonly string[];
  review?: GuideReview;
};

const reviewedDocs = {
  revision: '6baeb57192906fcb18e84c7fae398dbfca0ff86d',
  date: '2026-12-01',
};

export function reviewedGuideSource({ path, source = reviewedDocs }: GuideReview) {
  return {
    date: source.date,
    address: `https://github.com/RetroAchievements/docs/blob/${source.revision}/docs/${path}.md`,
  };
}

export const officialGuides: readonly OfficialGuide[] = [
  {
    id: 'retroachievements',
    title: 'RetroAchievements documentation',
    href: 'https://docs.retroachievements.org/',
    publisher: 'RetroAchievements',
    summary: 'Find account setup, supported emulators, and achievement rules.',
    topics: ['playing', 'support'],
    workspace: 'retroachievements',
  },
  {
    id: 'emulator-support',
    title: 'RetroAchievements emulator support',
    href: 'https://docs.retroachievements.org/general/emulator-support-and-issues.html',
    publisher: 'RetroAchievements',
    summary: 'Look up emulator and core support for your system.',
    topics: ['playing', 'support'],
    workspace: 'emulators',
    review: { path: 'general/emulator-support-and-issues' },
  },
  {
    id: 'libretro',
    title: 'RetroArch and Libretro documentation',
    href: 'https://docs.libretro.com/',
    publisher: 'Libretro',
    summary: 'Find core support, input settings, and save file guidance.',
    topics: ['playing', 'support'],
    workspace: 'emulators',
  },
  {
    id: 'how-achievements-work',
    title: 'How RetroAchievements works',
    href: 'https://docs.retroachievements.org/general/how-ra-works.html',
    publisher: 'RetroAchievements',
    summary: 'Learn how achievement sets, leaderboards, and Rich Presence work.',
    topics: ['playing'],
    workspace: 'retroachievements',
    review: { path: 'general/how-ra-works' },
  },
  {
    id: 'achievement-development',
    title: 'Getting started as an achievement developer',
    href: 'https://docs.retroachievements.org/developer-docs/getting-started-as-an-achievement-developer.html',
    publisher: 'RetroAchievements',
    summary:
      'Learn how to find a signal in game memory, write achievement conditions, and test them.',
    topics: ['creating'],
    review: { path: 'developer-docs/getting-started-as-an-achievement-developer' },
    followUp: ['junior-developer-program', 'development-claims', 'adding-hashes'],
  },
  {
    id: 'junior-developer-program',
    title: 'Junior Developer Program',
    href: 'https://docs.retroachievements.org/developer-docs/jr-dev-rules.html',
    publisher: 'RetroAchievements',
    summary:
      'Find the program rules, how junior developer work is reviewed, and graduation guidance.',
    topics: ['creating', 'contributing'],
    review: { path: 'developer-docs/jr-dev-rules' },
  },
  {
    id: 'development-claims',
    title: 'Development Claims',
    href: 'https://docs.retroachievements.org/guidelines/developers/claims-system.html',
    publisher: 'RetroAchievements',
    summary:
      'Check the official process for making, revising, collaborating on, or dropping a set claim.',
    topics: ['creating'],
    review: { path: 'guidelines/developers/claims-system' },
  },
  {
    id: 'retroachievements-faq',
    title: 'RetroAchievements FAQ',
    href: 'https://docs.retroachievements.org/general/faq.html',
    publisher: 'RetroAchievements',
    summary: 'Find help with account recovery, missing unlocks, and achievement bug reports.',
    topics: ['playing', 'support'],
    review: { path: 'general/faq' },
  },
  {
    id: 'ways-to-contribute',
    title: 'Ways to contribute to RetroAchievements',
    href: 'https://docs.retroachievements.org/general/ways-to-contribute.html',
    publisher: 'RetroAchievements',
    summary: 'Explore testing, feedback, artwork, and documentation contributions.',
    topics: ['contributing'],
    review: { path: 'general/ways-to-contribute' },
    followUp: ['player-compatibility-testing'],
  },
  {
    id: 'player-compatibility-testing',
    title: 'Player Compatibility Testing',
    href: 'https://docs.retroachievements.org/guidelines/content/player-compatibility-testing.html',
    publisher: 'RetroAchievements',
    summary:
      'Ask a set maintainer about testing a candidate hash. Follow their assignment, test conditions, and reporting instructions.',
    topics: ['playing', 'contributing'],
    review: {
      path: 'guidelines/content/player-compatibility-testing',
      source: { revision: '3d378ad85ffd1fc24bac7693a727dc962333eeff', date: '2026-12-07' },
    },
  },
  {
    id: 'adding-hashes',
    title: 'Adding Hashes',
    href: 'https://docs.retroachievements.org/guidelines/content/adding-hashes.html',
    publisher: 'RetroAchievements',
    summary:
      'Check the developer policy for adding a hash, including maintainer authority, QA approval, testing, and code notes.',
    topics: ['creating'],
    review: {
      path: 'guidelines/content/adding-hashes',
      source: { revision: '8855db8601d692b8ed0a440461c8220f7d3f5f2f', date: '2026-12-07' },
    },
    followUp: ['player-compatibility-testing'],
  },
  {
    id: 'retroachievements-setup',
    title: 'RetroAchievements setup guide',
    href: 'https://docs.retroachievements.org/general/setup-guide.html',
    publisher: 'RetroAchievements',
    summary: 'See the draft setup guide. Most emulator sections were pending at review.',
    topics: ['playing', 'support'],
    workspace: 'emulators',
    review: { path: 'general/setup-guide', draft: true },
  },
];

export const guideStartingPoints = [
  { label: 'Play with RetroAchievements', id: 'how-achievements-work' },
  { label: 'Create achievements', id: 'achievement-development' },
  { label: 'Get support', id: 'retroachievements-faq' },
  { label: 'Contribute to RetroAchievements', id: 'ways-to-contribute' },
];
