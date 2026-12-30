interface PageHeaderProps {
  title: string;
  description?: string;
  action?: React.ReactNode;
}

export function PageHeader({ title, description, action }: PageHeaderProps) {
  return (
    <div className="rounded-2xl border border-border/70 bg-card/60 px-5 py-5 backdrop-blur-sm sm:px-6">
      <div className="flex flex-col gap-4 sm:flex-row sm:items-start sm:justify-between">
      <div className="min-w-0">
        <h1 className="text-2xl font-bold tracking-tight md:text-3xl">
          {title}
        </h1>
        {description ? (
          <p className="mt-2 text-sm text-muted-foreground md:text-base">{description}</p>
        ) : null}
      </div>
      {action && <div className="shrink-0">{action}</div>}
      </div>
    </div>
  );
}
