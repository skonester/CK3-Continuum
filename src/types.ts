import type { SaveInspection, CompatibilityReport, ContentMigration, PortraitMigration } from '../native/index';
export type Slot = 'source' | 'reference' | 'witness';
export interface InspectedSave {
  name: string;
  inspectedAt: string;
  inspection: SaveInspection;
  compatibility?: CompatibilityReport;
}
export type Reply<T> = { ok: true; value: T } | { ok: false; error: string; cancelled?: boolean };
export interface ConversionSummary {
  outputName: string; reportName: string; profile: string; counts: Record<string, number>;
  outputBytes: number; outputSha256: string; warnings: string[]; engineTested: boolean;
  compatibilityAfter?: CompatibilityReport; contentMigration?: ContentMigration; portraitMigration?: PortraitMigration;
}
export type ConversionMode = 'roundtrip' | 'experimental-1.16.1-to-1.19.0.6' | 'experimental-random-regions-1.16.1-to-1.19.0.6' | 'experimental-1.19.0.6-to-1.20.0.3' | 'prepare-1.20-to-1.21' | 'repair-1.21';
export interface GameStatus { version: string | null; supported: boolean }
export interface DesktopBridge {
  checkCompatibility(): Promise<Reply<CompatibilityReport>>;
  gameStatus(): Promise<Reply<GameStatus>>;
  chooseGame(): Promise<Reply<GameStatus | null>>;
  convertSave(mode: ConversionMode): Promise<Reply<ConversionSummary | null>>;

  openSave(slot: Slot): Promise<Reply<InspectedSave | null>>;
  cancelInspection(): Promise<Reply<boolean>>;
  exportReport(): Promise<Reply<string | null>>;
}
declare global { interface Window { continuum?: DesktopBridge } }
