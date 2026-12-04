import { Check, Circle, FolderOpen, Heart, ShieldCheck, Terminal } from 'lucide-react';

const planned = [
  [
    'Identify more games',
    'Broader official game identification and supported-hash matching, with guidance when a different copy is needed.',
  ],
  [
    'Prepare and launch from the desktop',
    'Bring the existing preparation and save tools into the desktop app, then connect supported emulator setup and checked Play or Continue actions.',
  ],
  [
    'Put achievements at the center',
    'Show account points, distinct Beaten, Completed and Mastered milestones, and shared Working on goals across Home, Library and game pages.',
  ],
  [
    'Follow each play session',
    'Connect supported emulator observations to requested play modes, session return and progress refresh, with clear recovery when checks fail.',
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
          <h1 tabIndex={-1}>What’s next</h1>
          <p>Current features and planned work.</p>
        </div>
      </header>
      <section className="current-release">
        <div className="release-title">
          <FolderOpen size={24} />
          <h2>Library, recovery and saved progress</h2>
          <span className="current-label">This build</span>
        </div>
        <p>
          Scan your folders, save a local inventory, and review which files are present or missing.
          The desktop app and RADen CLI share the same library. Check selected NES/Famicom files
          against saved RetroAchievements data, view saved progress for your selected account, and
          review workspace backups and restores in Recovery.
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
            Reviewed workspace backup and restore
          </li>
          <li>
            <Check size={17} />
            File checks and saved account progress
          </li>
        </ul>
        <div className="command-example">
          <Terminal size={18} />
          <code>raden scan ~/Games</code>
        </div>
      </section>
      <section className="planned-features">
        <h2>Next in the desktop app</h2>
        <p className="section-intro">
          RADen already provides some preparation, save and emulator tools. These plans bring them
          into complete desktop workflows and add the experience shown in the prototype.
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
