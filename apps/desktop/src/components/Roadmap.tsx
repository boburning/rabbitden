import { Check, Circle, FolderOpen, Heart, ShieldCheck, Terminal } from 'lucide-react';

const planned = [
  [
    'Identify more games',
    'Broader official game identification and supported-hash matching, with guidance when a different copy is needed.',
  ],
  [
    'Prepare games and emulators',
    'Apply verified patches to separate copies, protect saves, and set up supported emulators.',
  ],
  [
    'Track progress and play modes',
    'Account progress, explicit Casual and Hardcore modes, and observations from supported emulators.',
  ],
  [
    'Use travel packs and play guides',
    'Travel packs, versioned play guides, play-along collections, and optional offline tooling.',
  ],
  [
    'Create achievement sets',
    'Creator Studio for set planning, authoring, validation, evidence, and maintenance.',
  ],
];

export function Roadmap() {
  return (
    <div className="roadmap-page">
      <header className="page-heading">
        <div>
          <h1>What’s next</h1>
          <p>Current features and planned work.</p>
        </div>
      </header>
      <section className="current-release">
        <div className="release-title">
          <FolderOpen size={24} />
          <h2>Local file inventory</h2>
          <span className="current-label">This build</span>
        </div>
        <p>
          Scan your folders, save a local inventory, and review which files are present or missing.
          The desktop app and RADen CLI share the same library. In the desktop app, check selected
          NES/Famicom files in iNES format against imported RetroAchievements data.
        </p>
        <ul className="delivered-list">
          <li>
            <Check size={17} />
            Read-only file scanning
          </li>
          <li>
            <Check size={17} />
            Saved local inventory
          </li>
          <li>
            <Check size={17} />
            SHA-256 file fingerprints
          </li>
          <li>
            <Check size={17} />
            Search and file inspection
          </li>
        </ul>
        <div className="command-example">
          <Terminal size={18} />
          <code>raden scan ~/Games</code>
        </div>
      </section>
      <section className="planned-features">
        <h2>Planned features</h2>
        <p className="section-intro">
          These features are planned and are not enabled in this build.
        </p>
        <ol>
          {planned.map(([name, detail]) => (
            <li key={name}>
              <Circle size={15} />
              <div>
                <h3>{name}</h3>
                <p>{detail}</p>
              </div>
              <span>Planned</span>
            </li>
          ))}
        </ol>
      </section>
      <div className="principles-row">
        <div>
          <ShieldCheck size={19} />
          <span>Your original files stay unchanged.</span>
        </div>
        <div>
          <Heart size={19} />
          <span>You keep control of your collection.</span>
        </div>
      </div>
    </div>
  );
}
