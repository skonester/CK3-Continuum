ï»¿export interface MetadataField { key: string; value: string }
export interface SectionSummary {
  key: string;
  occurrences: number;
  /** Sum of immediate entries over every block occurrence; includes tombstones and list atoms. */
  childEntries: number;
}
export interface SaveInspection {
  format: string;
  fileBytes: number;
  gamestateBytes: number;
  metadataBytes: number;
  gamestateSha256: string;
  /** ZIP gamestate CRC and size checked; false for plain text, which has no ZIP CRC. */
  crcVerified: boolean;
  /** Scalar fields in inner meta_data, retained as ordered entries (duplicates not collapsed). */
  metadata: MetadataField[];
  sections: SectionSummary[];
  tokenCount: number;
  maxDepth: number;
  elapsedMs: number;
}
/** Read-only, asynchronous Rust streaming inspection. Not a conversion or an engine compatibility test. */
export function inspectSave(filePath: string, maxBytes?: number): Promise<SaveInspection>;
export interface CompatibilityFinding { code: string; severity: 'error' | 'warning'; message: string; count: number; examples: string[] }
export interface CompatibilityReport { gamestateSha256: string; errorCount: number; warningCount: number; findings: CompatibilityFinding[]; checked: string[]; skipped: string[]; engineTested: boolean }
export interface ContentMigration { status: string; mapped: number; duplicatesRemoved: number; notes: string[] }
export interface PortraitMigration { status: string; examined: number; changed: number; preserved: number; sourceVersion: string; targetVersion: string; notes: string[] }
/** Read-only scoped compatibility audit; a clean result is not an engine compatibility certificate. */
export function lintSave(filePath: string, expected: string): Promise<CompatibilityReport>;

export interface ConversionChange { rule: string; path: string; start: number; end: number; replacementBytes: number; beforeSha256: string; afterSha256: string }
export interface ConversionResult {
  profile: string; sourceSha256: string; outputSha256: string;
  sourceGamestateSha256: string; outputGamestateSha256: string;
  outputBytes: number; unchangedSpansVerified: boolean; outputVerified: boolean;
  elapsedMs: number; changes: ConversionChange[]; referenceSha256?: string;
  /** What could not be carried over, for the player. The save is written anyway. */
  problems: string[];
  compatibilityBefore: CompatibilityReport; compatibilityAfter: CompatibilityReport;
  contentMigration?: ContentMigration; portraitMigration?: PortraitMigration;
}
/** Creates a new staged file, never replaces an existing path. Experimental; not engine-validated. */
export function writeCandidate(input: string, output: string, expected: string, mode: 'roundtrip' | 'experimental-1.16.1-to-1.19.0.6' | 'experimental-random-regions-1.16.1-to-1.19.0.6' | 'experimental-1.19.0.6-to-1.20.0.3' | 'restore-land', reference?: string): Promise<ConversionResult>;

export interface UpdateRule { id: string; name: string; edited: number; left: number; notes: string[] }
export interface UpdateResult {
  profile: string; sourceSha256: string; outputSha256: string; referenceSha256: string; witnessSha256?: string;
  sourceGamestateSha256: string; outputGamestateSha256: string;
  outputBytes: number; outputVerified: boolean; elapsedMs: number; rules: UpdateRule[]; problems: string[];
  compatibilityBefore: CompatibilityReport; compatibilityAfter: CompatibilityReport;
}
/** CK3 1.20 -> 1.21, before (prepare) and after (repair) the game's own conversion. Creates a new file. `gameDir` is the installed game's `game` folder; repair also needs the 1.20 save of the same date as `witness`. */
export function updateSave(input: string, output: string, expected: string, mode: 'prepare-1.20-to-1.21' | 'repair-1.21', reference: string, gameDir: string, witness?: string, userDir?: string, keepMods?: boolean): Promise<UpdateResult>;
