import { cn } from "@/lib/utils";

/**
 * The Oscar hydrant glyph, traced from the app icon in a 1024×1024 design space.
 * Fills with `currentColor`; the port ring and dot are cut out (even-odd) so the
 * surface behind shows through — the same artwork lives in `ios/` (OscarMark)
 * and `android/` (ic_oscar_mark.xml).
 */
export function OscarMark({
  className,
  ...props
}: React.SVGProps<SVGSVGElement>) {
  return (
    <svg
      viewBox="0 0 1024 1024"
      aria-hidden="true"
      focusable="false"
      className={cn("shrink-0", className)}
      {...props}
    >
      <g fill="currentColor" fillRule="evenodd">
        <path d="M476 131h72a14 14 0 0 1 14 14v70h-100v-70a14 14 0 0 1 14-14z" />
        <path d="M374 304a138 138 0 0 1 276 0z" />
        <rect x="329" y="322" width="366" height="50" rx="25" />
        <path d="M384 392h256a8 8 0 0 1 8 8v386a8 8 0 0 1-8 8h-256a8 8 0 0 1-8-8v-386a8 8 0 0 1 8-8zM512 454a116 116 0 1 0 0.01 0zM512 475a95 95 0 1 1-0.01 0zM512 520.5a49.5 49.5 0 1 0 0.01 0z" />
        <rect x="304" y="814" width="416" height="52" rx="16" />
        <rect x="307" y="443" width="47" height="191" rx="12" />
        <rect x="670" y="443" width="47" height="191" rx="12" />
        <rect x="255" y="485" width="37" height="105" rx="12" />
        <rect x="732" y="485" width="37" height="105" rx="12" />
      </g>
      <g
        fill="none"
        stroke="currentColor"
        strokeWidth="44"
        strokeLinecap="round"
      >
        <path d="M244 382a173 173 0 0 0 0 264" />
        <path d="M174 327a260 260 0 0 0 0 374" />
        <path d="M780 382a173 173 0 0 1 0 264" />
        <path d="M850 327a260 260 0 0 1 0 374" />
      </g>
    </svg>
  );
}

/** The app icon: white mark on the brand gradient tile. Size via `className` (defaults to 40px). */
export function OscarLogoTile({ className }: { className?: string }) {
  return (
    <span
      className={cn(
        "inline-flex h-10 w-10 shrink-0 items-center justify-center rounded-[26%] bg-brand-gradient text-white shadow-md shadow-brand-blue/30",
        className,
      )}
    >
      <OscarMark className="h-full w-full" />
    </span>
  );
}

/** Tile plus the "Oscar" wordmark, for headers and the mobile auth pages. */
export function OscarWordmark({
  className,
  tileClassName,
  textClassName,
}: {
  className?: string;
  tileClassName?: string;
  textClassName?: string;
}) {
  return (
    <span className={cn("inline-flex items-center gap-2.5", className)}>
      <OscarLogoTile className={cn("h-8 w-8", tileClassName)} />
      <span
        className={cn(
          "text-lg font-bold tracking-tight text-foreground",
          textClassName,
        )}
      >
        Oscar
      </span>
    </span>
  );
}
