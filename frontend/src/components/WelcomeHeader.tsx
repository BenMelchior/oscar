import { OscarMark } from "@/components/brand/OscarLogo";

function greetingFor(date: Date): string {
  const hour = date.getHours();
  if (hour < 5) return "Gute Nacht";
  if (hour < 11) return "Guten Morgen";
  if (hour < 18) return "Guten Tag";
  return "Guten Abend";
}

/** Hero of the Übersicht: greeting, date and the brand mark on the gradient. */
export function WelcomeHeader({ name }: { name?: string | null }) {
  const now = new Date();
  const dateLabel = now.toLocaleDateString("de-DE", {
    weekday: "long",
    day: "numeric",
    month: "long",
    year: "numeric",
  });
  const firstName = name?.trim().split(/\s+/)[0];

  return (
    <section className="relative overflow-hidden rounded-2xl bg-brand-gradient px-6 py-6 text-white shadow-lg shadow-brand-blue/20 sm:px-8 sm:py-8">
      <OscarMark className="pointer-events-none absolute -bottom-16 -right-10 h-64 w-64 text-white/[0.12] sm:h-72 sm:w-72" />
      <div className="pointer-events-none absolute inset-0 bg-[radial-gradient(ellipse_at_top_left,rgba(255,255,255,0.18)_0%,transparent_55%)]" />
      <div className="relative">
        <p className="text-sm font-medium capitalize text-white/80">
          {dateLabel}
        </p>
        <h1 className="mt-1 text-2xl font-bold tracking-tight sm:text-3xl">
          {greetingFor(now)}
          {firstName ? `, ${firstName}` : ""}
        </h1>
      </div>
    </section>
  );
}
