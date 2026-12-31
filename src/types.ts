import type { SaveInspection, CompatibilityReport, ContentMigration, PortraitMigration } from '../native/index';

export interface Arms { pattern: string; color1: string; color2: string; emblem: string }
/** What a save says about itself in its header. */
export interface Save {
  path: string; name: string; modified: number; bytes: number;
  /** False for binary saves (Ironman) and files that are not saves. */
  readable: boolean;
  version: string; date: string; player: string; title: string; ironman: boolean;
  /** How many mods the campaign was played with. */
  mods: number;
  arms: Arms | null;
  /** The conversion that wrote this save, if this app made it. */
  profile: string | null;
}
export type ConversionMode = 'roundtrip' | 'experimental-1.16.1-to-1.19.0.6' | 'experimental-random-regions-1.16.1-to-1.19.0.6' | 'experimental-1.19.0.6-to-1.20.0.3' | 'prepare-1.20-to-1.21' | 'repair-1.21';
export interface ConversionRequest { mode: ConversionMode; source: string; witness?: string; reference?: string; keepMods?: boolean }
export interface ConversionSummary {
  output: Save;
  outputName: string; reportName: string; profile: string; counts: Record<string, number>;
  outputBytes: number; outputSha256: string; warnings: string[]; engineTested: boolean;
  compatibilityAfter?: CompatibilityReport; contentMigration?: ContentMigration; portraitMigration?: PortraitMigration;
  /** What the player should know about how faces were carried over. */
  faces?: string[];
  /** What could not be carried over. The save was written anyway. */
  problems: string[];
}
export interface InspectedSave { name: string; inspectedAt: string; inspection: SaveInspection }
export interface GameStatus { version: string | null; supported: boolean; steam: boolean }
export interface Library { folder: string | null; saves: Save[] }
export type Reply<T> = { ok: true; value: T } | { ok: false; error: string; cancelled?: boolean };
export type Phase = 'read' | 'write';

export interface DesktopBridge {
  listSaves(): Promise<Reply<Library>>;
  browse(title: string): Promise<Reply<Save | null>>;
  addDropped(file: File): Promise<Reply<Save>>;
  reveal(path: string): Promise<Reply<void>>;
  inspect(path: string): Promise<Reply<InspectedSave>>;
  lint(path: string): Promise<Reply<CompatibilityReport>>;
  convert(request: ConversionRequest): Promise<Reply<ConversionSummary | null>>;
  exportReport(path: string): Promise<Reply<string | null>>;
  cancel(): Promise<Reply<boolean>>;
  bundledReferences(): Promise<Reply<string[]>>;
  gameStatus(): Promise<Reply<GameStatus>>;
  chooseGame(): Promise<Reply<GameStatus | null>>;
  launchGame(): Promise<Reply<void>>;
  onProgress(listener: (phase: Phase) => void): void;
}
declare global { interface Window { continuum?: DesktopBridge } }
