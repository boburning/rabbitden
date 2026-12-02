import { Check, Circle, FolderOpen, Heart, ShieldCheck, Terminal } from 'lucide-react';

const planned = [
  [
    'Know which copy works',
    'Official game identification, supported-hash matching, and clear guidance when a different copy is needed.',
  ],
  [
    'Prepare with confidence',
    'Verified patches to separate copies, protected saves, and supported emulator setup.',
  ],
  [
    'Make every session count',
    'Account progress, explicit Casual and Hardcore modes, and honest observations from supported emulators.',
  ],
  [
    'Take your collection further',
    'Travel packs, versioned play guides, play-along collections, and optional offline tooling.',
  ],
  [
    'Build something worth earning',
    'Creator Studio for set planning, authoring, validation, evidence, and maintenance.',
  ],
];

export function Roadmap() {
  return (
    <div className="roadmap-page">
      <header className="page-heading">
        <div>
          <h1>Growing the den</h1>
          <p>The first foundation, and what it makes possible.</p>
        </div>
      </header>
      <section className="current-release">
        <div className="release-title">
          <FolderOpen size={24} />
          <h2>A real local library</h2>
          <span className="current-label">This build</span>
        </div>
        <p>
          Inventory files in your own folders, keep a local record, and review what is present or
          missing. The desktop app and RADen CLI share the same library.
        </p>
        <ul className="delivered-list">
          <li>
            <Check size={17} />
            Read-only file scanning
          </li>
          <li>
            <Check size={17} />
            Local library persistence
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
        <h2>Where we’re headed</h2>
        <p className="section-intro">
          These are planned capabilities. They are not enabled in this build.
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
          <span>Your originals stay safe.</span>
        </div>
        <div>
          <Heart size={19} />
          <span>Your collection stays yours.</span>
        </div>
      </div>
    </div>
  );
}
