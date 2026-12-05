import type { PpssppPackage } from '@rabbitden/contracts';

export const ppssppPackages = {
  portable_zip: {
    name: 'ZIP',
    pickerTitle: 'Choose a PPSSPP portable ZIP',
    article: 'a ZIP',
    release: 'Windows x64 portable ZIP',
    extensions: ['zip'],
    saved: 'PPSSPP archive saved on this device.',
  },
  app_image: {
    name: 'AppImage',
    pickerTitle: 'Choose PPSSPP AppImage',
    article: 'an AppImage',
    release: 'Linux x64 AppImage',
    extensions: ['AppImage', 'appimage'],
    saved: 'PPSSPP AppImage saved on this device.',
  },
} satisfies Record<
  PpssppPackage,
  {
    name: string;
    pickerTitle: string;
    article: string;
    release: string;
    extensions: string[];
    saved: string;
  }
>;
