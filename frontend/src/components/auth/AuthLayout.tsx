import { Link } from "@tanstack/react-router";
import {
  BellRing,
  CalendarClock,
  GraduationCap,
  Moon,
  Sun,
} from "lucide-react";
import { OscarMark, OscarWordmark } from "@/components/brand/OscarLogo";
import { Button } from "@/components/ui/button";
import { useTheme } from "@/lib/theme";

interface AuthLayoutProps {
  children: React.ReactNode;
  /** One-line context under the mobile wordmark, e.g. "Anmelden, um fortzufahren". */
  mobileSubtitle?: string;
}

const highlights = [
  {
    icon: BellRing,
    title: "Alarme in Echtzeit",
    text: "Einsätze landen sofort auf allen Geräten.",
  },
  {
    icon: CalendarClock,
    title: "Dienstpläne & Schichten",
    text: "Wer ist wann auf welchem Fahrzeug – immer aktuell.",
  },
  {
    icon: GraduationCap,
    title: "Lehrrettungswache",
    text: "Praktika und Bewertungen an einem Ort.",
  },
];

/**
 * Two-pane auth shell: brand panel on the left (desktop), form on the right.
 * Owns the theme toggle so the auth pages only render their form.
 */
export function AuthLayout({ children, mobileSubtitle }: AuthLayoutProps) {
  const { setTheme, resolvedTheme } = useTheme();

  return (
    <div className="flex min-h-screen bg-background">
      <aside className="relative hidden flex-1 overflow-hidden bg-brand-gradient text-white lg:flex">
        {/* Decorative: oversized mark bleeding off the panel, soft light blobs. */}
        <OscarMark className="pointer-events-none absolute -bottom-32 -right-24 h-[42rem] w-[42rem] text-white/[0.08]" />
        <div className="pointer-events-none absolute -left-24 -top-24 h-96 w-96 rounded-full bg-white/10 blur-3xl" />
        <div className="pointer-events-none absolute inset-0 bg-[radial-gradient(ellipse_at_top_right,rgba(255,255,255,0.18)_0%,transparent_55%)]" />

        <div className="relative z-10 flex w-full flex-col justify-between px-12 py-12 xl:px-16">
          <Link
            to="/auth/login"
            className="inline-flex w-fit items-center gap-3 rounded-xl focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-white/70"
          >
            <span className="flex h-12 w-12 items-center justify-center rounded-[26%] bg-white/15 ring-1 ring-inset ring-white/30 backdrop-blur">
              <OscarMark className="h-9 w-9" />
            </span>
            <span className="text-2xl font-bold tracking-tight">Oscar</span>
          </Link>

          <div className="max-w-lg">
            <h1 className="text-4xl font-bold leading-tight tracking-tight xl:text-5xl">
              Dein Feuerwehr-
              <br />
              Dienstinformationssystem.
            </h1>
            <p className="mt-5 max-w-md text-lg text-white/85">
              Alarme, Dienstpläne und Lehrrettungswache – in Echtzeit, auf Web,
              iOS und Android.
            </p>

            <ul className="mt-10 space-y-4">
              {highlights.map(({ icon: Icon, title, text }) => (
                <li key={title} className="flex items-start gap-4">
                  <span className="mt-0.5 flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-white/15 ring-1 ring-inset ring-white/25">
                    <Icon className="h-5 w-5" />
                  </span>
                  <div>
                    <p className="font-semibold">{title}</p>
                    <p className="text-sm text-white/75">{text}</p>
                  </div>
                </li>
              ))}
            </ul>
          </div>

          <p className="text-xs text-white/60">
            Passwortlos · Sicher · Single-Tenant
          </p>
        </div>
      </aside>

      <div className="relative flex flex-1 flex-col px-6 py-8 sm:px-12 lg:justify-center lg:px-20 lg:py-12">
        <Button
          variant="ghost"
          size="icon"
          className="absolute right-4 top-4 rounded-xl text-muted-foreground"
          onClick={() => setTheme(resolvedTheme === "dark" ? "light" : "dark")}
          aria-label="Design wechseln"
        >
          {resolvedTheme === "dark" ? (
            <Sun className="h-4 w-4" />
          ) : (
            <Moon className="h-4 w-4" />
          )}
        </Button>

        <div className="mx-auto w-full max-w-[420px]">
          <div className="mb-10 lg:hidden">
            <OscarWordmark tileClassName="h-11 w-11" textClassName="text-2xl" />
            {mobileSubtitle && (
              <p className="mt-3 text-sm text-muted-foreground">
                {mobileSubtitle}
              </p>
            )}
          </div>
          {children}
        </div>
      </div>
    </div>
  );
}
