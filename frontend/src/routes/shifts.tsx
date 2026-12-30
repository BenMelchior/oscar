import { useCallback, useEffect, useMemo, useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { AppLayout } from '@/components/AppLayout';
import { ShiftContiguousBlockTable } from '@/components/ShiftContiguousBlockTable';
import {
  blockCalendarAnchorIso,
  groupContiguousShiftBlocks,
  sameLocalCalendarDay,
  formatShiftDayHeading,
} from '@/lib/shift-blocks';
import { cn } from '@/lib/utils';
import { PageHeader } from '@/components/PageHeader';
import { Card, CardContent } from '@/components/ui/card';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { fetchMe } from '@/lib/auth';
import { fetchMyShifts, fetchMemberShifts, searchRosterMembers } from '@/lib/api';
import { Activity, Loader2, UserSearch } from 'lucide-react';

export function ShiftsPage() {
  const { data: user } = useQuery({ queryKey: ['me'], queryFn: fetchMe });
  const canViewMemberShifts =
    user?.permissions?.includes('rosters:view_member_shifts') ?? false;

  const [memberSearch, setMemberSearch] = useState('');
  const [debouncedSearch, setDebouncedSearch] = useState('');
  const [selectedMember, setSelectedMember] = useState<{
    id: string;
    displayName: string;
    handle: string;
  } | null>(null);
  const [searchOpen, setSearchOpen] = useState(false);

  useEffect(() => {
    const t = window.setTimeout(() => setDebouncedSearch(memberSearch.trim()), 300);
    return () => window.clearTimeout(t);
  }, [memberSearch]);

  const { data: searchHits = [], isFetching: searchLoading } = useQuery({
    queryKey: ['roster-member-search', debouncedSearch],
    queryFn: () => searchRosterMembers(debouncedSearch),
    enabled: canViewMemberShifts && debouncedSearch.length >= 2,
  });

  const { data: myShifts, isLoading: myLoading, error: myError } = useQuery({
    queryKey: ['my-shifts', 'current'],
    queryFn: () => fetchMyShifts('current'),
    enabled: !selectedMember,
  });

  const {
    data: memberShifts,
    isLoading: memberShiftsLoading,
    error: memberShiftsError,
  } = useQuery({
    queryKey: ['member-shifts', selectedMember?.id, 'current'],
    queryFn: () => fetchMemberShifts(selectedMember!.id, 'current'),
    enabled: !!selectedMember,
  });

  const shifts = selectedMember ? memberShifts : myShifts;
  const loading = selectedMember ? memberShiftsLoading : myLoading;
  const error = selectedMember ? memberShiftsError : myError;

  const highlightHandle = selectedMember?.handle ?? user?.handle ?? null;

  const shiftBlocks = useMemo(
    () => (shifts && shifts.length > 0 ? groupContiguousShiftBlocks(shifts) : []),
    [shifts]
  );

  const onPickMember = useCallback(
    (hit: { id: string; displayName: string; handle: string }) => {
      setSelectedMember(hit);
      setMemberSearch('');
      setDebouncedSearch('');
      setSearchOpen(false);
    },
    []
  );

  return (
    <AppLayout>
      <div className="space-y-8">
        <PageHeader
          title="Schichten"
        />

        {canViewMemberShifts && (
          <section className="space-y-3 rounded-lg border border-border bg-card p-4">
            <Label htmlFor="member-search" className="flex items-center gap-2 text-sm font-medium">
              <UserSearch className="h-4 w-4" />
              Anderes Mitglied suchen
            </Label>
            <div className="relative flex flex-col gap-2 sm:flex-row sm:items-start">
              <Input
                id="member-search"
                value={memberSearch}
                onChange={(e) => {
                  setMemberSearch(e.target.value);
                  setSearchOpen(true);
                }}
                onFocus={() => setSearchOpen(true)}
                placeholder="Name oder Handle (mind. 2 Zeichen)"
                autoComplete="off"
                className="sm:max-w-md"
              />
              {selectedMember && (
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  onClick={() => setSelectedMember(null)}
                >
                  Eigene Schichten
                </Button>
              )}
            </div>
            {searchOpen && debouncedSearch.length >= 2 && (
              <div className="relative z-10 sm:max-w-md">
                <div className="absolute left-0 right-0 top-0 max-h-56 overflow-auto rounded-md border border-border bg-popover shadow-md">
                  {searchLoading && (
                    <div className="flex items-center gap-2 px-3 py-2 text-sm text-muted-foreground">
                      <Loader2 className="h-4 w-4 animate-spin" />
                      Suche…
                    </div>
                  )}
                  {!searchLoading && searchHits.length === 0 && (
                    <p className="px-3 py-2 text-sm text-muted-foreground">Keine Treffer</p>
                  )}
                  {!searchLoading &&
                    searchHits.map((h) => (
                      <button
                        key={h.id}
                        type="button"
                        className="block w-full px-3 py-2 text-left text-sm hover:bg-muted"
                        onMouseDown={(e) => e.preventDefault()}
                        onClick={() =>
                          onPickMember({
                            id: h.id,
                            displayName: h.displayName,
                            handle: h.handle,
                          })
                        }
                      >
                        <span className="font-medium">{h.displayName}</span>
                        <span className="ml-2 text-muted-foreground">{h.handle}</span>
                      </button>
                    ))}
                </div>
              </div>
            )}
          </section>
        )}

        {selectedMember && (
          <p className="text-sm text-muted-foreground">
            Schichten für{' '}
            <span className="font-medium text-foreground">{selectedMember.displayName}</span>
            <span className="ml-1 text-muted-foreground">({selectedMember.handle})</span>
          </p>
        )}

        <section className="space-y-4">
          {loading && (
            <Card>
              <CardContent className="flex items-center justify-center gap-2 py-12">
                <Loader2 className="h-5 w-5 animate-spin text-muted-foreground" />
                <span className="text-sm text-muted-foreground">Wird geladen...</span>
              </CardContent>
            </Card>
          )}
          {error && (
            <Card className="border-destructive/50">
              <CardContent className="py-6 text-sm text-destructive">
                {(error as Error).message}
              </CardContent>
            </Card>
          )}
          {!loading && !error && (!shifts || shifts.length === 0) && (
            <Card className="border-dashed">
              <CardContent className="flex flex-col items-center justify-center py-12 text-center">
                <Activity className="mx-auto h-12 w-12 text-muted-foreground/70" />
                <p className="mt-3 text-sm text-muted-foreground">
                  {selectedMember
                    ? 'Keine aktuellen oder kommenden Schichten für dieses Mitglied.'
                    : 'Keine aktuellen oder kommenden Schichten.'}
                </p>
              </CardContent>
            </Card>
          )}
          {!loading &&
            !error &&
            shiftBlocks.map((block, i) => {
              const dayStart = blockCalendarAnchorIso(block);
              const prevDay = i > 0 ? blockCalendarAnchorIso(shiftBlocks[i - 1]) : null;
              const showDayHeading =
                i === 0 || (prevDay != null && !sameLocalCalendarDay(dayStart, prevDay));

              return (
                <div
                  key={block.segments.map((s) => s.shift.id).join('-')}
                  className="space-y-3"
                >
                  {showDayHeading && (
                    <div
                      className={cn(
                        'text-sm font-semibold capitalize text-foreground/90',
                        i > 0 && 'mt-8 border-t border-border pt-6'
                      )}
                      role="presentation"
                    >
                      {formatShiftDayHeading(dayStart)}
                    </div>
                  )}
                  <ShiftContiguousBlockTable
                    block={block}
                    highlightHandle={highlightHandle}
                  />
                </div>
              );
            })}
        </section>
      </div>
    </AppLayout>
  );
}
