/**
 * Tipos de dominio del frontend.
 * Reflejan el modelo del plan (sección 5). Cuando exista el núcleo real,
 * estos tipos se generarán o se contrastarán con los de Rust.
 */

export type Platform = "windows" | "linux" | "macos";

export type LicenseCode =
  | "freeware"
  | "open_source"
  | "own_title"
  | "publisher_agreement";

export interface License {
  code: LicenseCode;
  name: string;
  permitsRedistribution: boolean;
}

export interface Requirements {
  minimum: string;
  recommended: string;
}

export interface Origin {
  sourceName: string;
  publisher: string;
  agreementRef: string;
}

export type CatalogStatus = "listed" | "withdrawn";

export interface Game {
  slug: string;
  title: string;
  publisher: string;
  version: string;
  sizeBytes: number;
  releaseDate: string;
  description: string;
  genres: string[];
  tags: string[];
  platforms: Platform[];
  license: License;
  origin: Origin;
  requirements: Requirements;
  /** Color de portada y capturas. Sustituye a imágenes externas en el MVP de la UI. */
  coverColor: string;
  screenshotColors: string[];
  /** false si la autorización está revocada o no existe para el origen actual. */
  authorized: boolean;
  /** Motivo visible cuando authorized es false. */
  unauthorizedReason?: string;
  catalogStatus: CatalogStatus;
}

export interface InstalledGame {
  slug: string;
  installedVersion: string;
  latestVersion: string;
  installPath: string;
  sizeOnDiskBytes: number;
  installedAt: string;
  lastPlayedAt?: string;
  favorite: boolean;
  hidden: boolean;
}

/** Juego instalado tal como lo muestra la biblioteca. Solo incluye lo que el núcleo ya conoce. */
export interface JuegoInstaladoResumen {
  slug: string;
  title: string;
  installPath: string;
}

export interface InstallEvent {
  slug: string;
  action: "install" | "update" | "uninstall" | "verify" | "withdrawn_detected";
  version: string;
  result: "ok" | "failed";
  occurredAt: string;
  detail?: string;
}

export type DownloadState =
  | "queued"
  | "running"
  | "paused"
  | "downloaded"
  | "installed"
  | "verifying"
  | "extracting"
  | "completed"
  | "failed"
  | "cancelled";

export interface DownloadItem {
  id: string;
  slug: string;
  title: string;
  state: DownloadState;
  bytesDone: number;
  bytesTotal: number;
  bytesPerSecond: number;
  errorMessage?: string;
  installDir: string;
}

export type NotificationLevel = "info" | "warning" | "error";

export interface AppNotification {
  id: string;
  level: NotificationLevel;
  kind: "download_completed" | "verification_failed" | "withdrawn" | "update_available" | "index_outdated";
  title: string;
  body: string;
  gameSlug?: string;
  createdAt: string;
  read: boolean;
}

export interface ErrorEntry {
  id: string;
  occurredAt: string;
  level: NotificationLevel;
  module: string;
  code: string;
  message: string;
}

export type Theme = "system" | "light" | "dark";

export interface Settings {
  language: "es" | "en";
  theme: Theme;
  defaultInstallDir: string;
  maxConcurrentDownloads: number;
  /** 0 significa sin límite. */
  maxBytesPerSecond: number;
  maxRetries: number;
  indexCheckIntervalHours: number;
  indexSequence: number;
  indexSignedAt: string;
  publicKeyId: string;
}
