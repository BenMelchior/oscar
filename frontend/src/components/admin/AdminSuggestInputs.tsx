import { useEffect, useMemo, useRef, useState } from 'react';
import { Input } from '@/components/ui/input';
import { cn } from '@/lib/utils';
import type { UserListItem } from '@/lib/admin-api';

const MAX_SUGGESTIONS = 25;

export type NameOption = {
  value: string;
  label: string;
  hint?: string;
};

function userMatchesQuery(u: UserListItem, t: string): boolean {
  const parts = [
    u.handle,
    u.firstname ?? '',
    u.name ?? '',
    u.displayName ?? '',
    u.email ?? '',
  ]
    .join(' ')
    .toLowerCase();
  return parts.includes(t);
}

export function AdminUserSuggestInput({
  users,
  onPick,
  disabled,
  placeholder = 'Suche nach Name, Kennung oder E-Mail…',
  id,
  className,
}: {
  users: UserListItem[];
  onPick: (userId: string) => void;
  disabled?: boolean;
  placeholder?: string;
  id?: string;
  className?: string;
}) {
  const [q, setQ] = useState('');
  const [open, setOpen] = useState(false);
  const wrapRef = useRef<HTMLDivElement>(null);

  const filtered = useMemo(() => {
    const t = q.trim().toLowerCase();
    if (!t) return [];
    return users.filter((u) => userMatchesQuery(u, t)).slice(0, MAX_SUGGESTIONS);
  }, [users, q]);

  useEffect(() => {
    const onDoc = (e: MouseEvent) => {
      if (wrapRef.current && !wrapRef.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    document.addEventListener('mousedown', onDoc);
    return () => document.removeEventListener('mousedown', onDoc);
  }, []);

  const showList = open && q.trim().length > 0 && !disabled;

  return (
    <div ref={wrapRef} className={cn('relative w-full min-w-0', className)}>
      <Input
        id={id}
        type="search"
        autoComplete="off"
        value={q}
        disabled={disabled}
        placeholder={placeholder}
        onChange={(e) => {
          setQ(e.target.value);
          setOpen(true);
        }}
        onFocus={() => setOpen(true)}
        aria-autocomplete="list"
        aria-expanded={showList}
      />
      {showList && (
        <ul
          className="absolute z-50 mt-1 max-h-60 w-full overflow-auto rounded-md border border-border bg-popover text-popover-foreground shadow-md"
          role="listbox"
        >
          {filtered.length === 0 ? (
            <li className="px-3 py-2 text-sm text-muted-foreground">Keine passenden Benutzer</li>
          ) : (
            filtered.map((u) => (
              <li key={u.id} role="option">
                <button
                  type="button"
                  className="w-full px-3 py-2 text-left text-sm hover:bg-muted focus-visible:bg-muted focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset"
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={() => {
                    onPick(u.id);
                    setQ('');
                    setOpen(false);
                  }}
                >
                  <span className="font-medium">{u.displayName || u.handle}</span>
                  <span className="text-muted-foreground"> · {u.handle}</span>
                  {u.email ? (
                    <span className="block truncate text-xs text-muted-foreground">{u.email}</span>
                  ) : null}
                </button>
              </li>
            ))
          )}
        </ul>
      )}
    </div>
  );
}

export function AdminNameSuggestInput({
  options,
  onPick,
  disabled,
  placeholder = 'Suche nach Name…',
  id,
  className,
}: {
  options: NameOption[];
  onPick: (value: string) => void;
  disabled?: boolean;
  placeholder?: string;
  id?: string;
  className?: string;
}) {
  const [q, setQ] = useState('');
  const [open, setOpen] = useState(false);
  const wrapRef = useRef<HTMLDivElement>(null);

  const filtered = useMemo(() => {
    const t = q.trim().toLowerCase();
    if (!t) return [];
    return options
      .filter((o) => o.label.toLowerCase().includes(t))
      .slice(0, MAX_SUGGESTIONS);
  }, [options, q]);

  useEffect(() => {
    const onDoc = (e: MouseEvent) => {
      if (wrapRef.current && !wrapRef.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    document.addEventListener('mousedown', onDoc);
    return () => document.removeEventListener('mousedown', onDoc);
  }, []);

  const showList = open && q.trim().length > 0 && !disabled;

  return (
    <div ref={wrapRef} className={cn('relative w-full min-w-0', className)}>
      <Input
        id={id}
        type="search"
        autoComplete="off"
        value={q}
        disabled={disabled}
        placeholder={placeholder}
        onChange={(e) => {
          setQ(e.target.value);
          setOpen(true);
        }}
        onFocus={() => setOpen(true)}
        aria-autocomplete="list"
        aria-expanded={showList}
      />
      {showList && (
        <ul
          className="absolute z-50 mt-1 max-h-60 w-full overflow-auto rounded-md border border-border bg-popover text-popover-foreground shadow-md"
          role="listbox"
        >
          {filtered.length === 0 ? (
            <li className="px-3 py-2 text-sm text-muted-foreground">Keine Treffer</li>
          ) : (
            filtered.map((o) => (
              <li key={o.value} role="option">
                <button
                  type="button"
                  className="w-full px-3 py-2 text-left text-sm hover:bg-muted focus-visible:bg-muted focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset"
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={() => {
                    onPick(o.value);
                    setQ('');
                    setOpen(false);
                  }}
                >
                  <span className="font-medium">{o.label}</span>
                  {o.hint ? (
                    <span className="block truncate text-xs text-muted-foreground">{o.hint}</span>
                  ) : null}
                </button>
              </li>
            ))
          )}
        </ul>
      )}
    </div>
  );
}
