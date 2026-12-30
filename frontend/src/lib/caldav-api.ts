import { authFetch } from "@/lib/auth";
import { demoGuardMessage } from "@/lib/instance";

/** One connected device (calendar app). The password itself is only ever shown at issue time. */
export type CalDavAppPassword = {
  id: string;
  name: string;
  /** First four characters of the password, for recognising the device. */
  prefix: string;
  createdAt: string;
  lastUsedAt: string | null;
};

export type CalDavAccount = {
  /** `${DAV_PUBLIC_URL}/dav/` */
  serverUrl: string;
  principalUrl: string;
  /** The user's handle; the email address works as well. */
  username: string;
  useSsl: boolean;
  /** Active only, newest first. */
  appPasswords: CalDavAppPassword[];
};

export type IssueCalDavAppPasswordRequest = { name: string };

export type IssuedCalDavAppPassword = CalDavAppPassword & {
  /** Plaintext, shown exactly once: "abcd-efgh-ijkl-mnop-qrst-uvwx". */
  password: string;
  username: string;
  serverUrl: string;
  principalUrl: string;
};

export type CreateCalDavProfileTicketRequest = { name: string };

/** Single-use iOS/macOS profile download, valid for 10 minutes. */
export type CalDavProfileTicket = { url: string; expiresAt: string };

/** Keeps the HTTP status so the page can tell "not available on this server" (503) apart. */
export class CalDavApiError extends Error {
  readonly status: number;

  constructor(status: number, message: string) {
    super(message);
    this.name = "CalDavApiError";
    this.status = status;
  }
}

export const caldavKeys = {
  all: ["caldav"] as const,
  account: () => [...caldavKeys.all, "account"] as const,
};

async function caldavFetch(
  path: string,
  init?: RequestInit,
  fallback = "Aktion fehlgeschlagen.",
): Promise<Response> {
  const res = await authFetch(path, {
    ...init,
    headers: {
      "Content-Type": "application/json",
      ...init?.headers,
    },
  });
  if (!res.ok) {
    if (res.status === 401) throw new CalDavApiError(401, "Session expired");
    if (res.status === 403)
      throw new CalDavApiError(
        403,
        (await demoGuardMessage(res)) ?? "Keine Berechtigung",
      );
    if (res.status === 503) {
      throw new CalDavApiError(
        503,
        "Kalender-Apps sind auf diesem Server nicht verfügbar.",
      );
    }
    if (res.status === 409) {
      throw new CalDavApiError(
        409,
        "Es sind bereits 10 Geräte verbunden. Entferne zuerst ein Gerät.",
      );
    }
    if (res.status === 422) {
      throw new CalDavApiError(
        422,
        "Der Gerätename muss 1–100 Zeichen lang sein.",
      );
    }
    const err = await res.json().catch(() => ({ error: res.statusText }));
    throw new CalDavApiError(
      res.status,
      (err as { error?: string }).error ?? fallback,
    );
  }
  return res;
}

export async function fetchCalDavAccount(): Promise<CalDavAccount> {
  const res = await caldavFetch(
    "/api/auth/me/caldav",
    undefined,
    "Kalender-Apps konnten nicht geladen werden.",
  );
  return (await res.json()) as CalDavAccount;
}

export async function issueCalDavAppPassword(
  req: IssueCalDavAppPasswordRequest,
): Promise<IssuedCalDavAppPassword> {
  const res = await caldavFetch(
    "/api/auth/me/caldav/app-passwords",
    { method: "POST", body: JSON.stringify(req) },
    "Passwort konnte nicht erzeugt werden.",
  );
  return (await res.json()) as IssuedCalDavAppPassword;
}

export async function revokeCalDavAppPassword(id: string): Promise<void> {
  await caldavFetch(
    `/api/auth/me/caldav/app-passwords/${encodeURIComponent(id)}`,
    { method: "DELETE" },
    "Gerät konnte nicht entfernt werden.",
  );
}

export async function createCalDavProfileTicket(
  req: CreateCalDavProfileTicketRequest,
): Promise<CalDavProfileTicket> {
  const res = await caldavFetch(
    "/api/auth/me/caldav/profile-tickets",
    { method: "POST", body: JSON.stringify(req) },
    "Profil konnte nicht erstellt werden.",
  );
  return (await res.json()) as CalDavProfileTicket;
}
