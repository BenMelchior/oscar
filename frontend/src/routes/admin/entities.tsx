import { Link } from '@tanstack/react-router';
import { AppLayout } from '@/components/AppLayout';
import { Card, CardContent } from '@/components/ui/card';
import { PageHeader } from '@/components/PageHeader';
import { Button } from '@/components/ui/button';
import { fetchEntities, type EntityListItem } from '@/lib/admin-api';
import { useQuery } from '@tanstack/react-query';
import { Loader2, Pencil, Star } from 'lucide-react';
import { Badge } from '@/components/ui/badge';

function EntityRow({ entity }: { entity: EntityListItem }) {
  return (
    <tr className="border-b border-border last:border-0 hover:bg-muted/30 transition-colors">
      <td
        className="px-5 py-3.5 text-muted-foreground"
        title={entity.isPrimary ? 'Primäre Einheit' : 'Nicht primär'}
      >
        {entity.isPrimary ? (
          <Badge variant="warning" className="inline-flex items-center gap-1">
            <Star className="h-3.5 w-3.5 fill-current" aria-hidden />
            Primär
          </Badge>
        ) : (
          <Star className="h-4 w-4 opacity-30" aria-hidden />
        )}
      </td>
      <td className="px-5 py-3.5">
        <span className="font-medium">{entity.name}</span>
      </td>
      <td className="px-5 py-3.5 text-muted-foreground tabular-nums">{entity.userCount}</td>
      <td className="px-5 py-3.5 text-right w-20">
        <Link to="/admin/entities/$entityId" params={{ entityId: entity.id }}>
          <Button size="icon" variant="ghost" className="h-8 w-8" aria-label={`${entity.name} bearbeiten`}>
            <Pencil className="h-4 w-4" />
          </Button>
        </Link>
      </td>
    </tr>
  );
}

export function AdminEntitiesPage() {
  const { data: entities, isLoading } = useQuery({
    queryKey: ['admin', 'entities'],
    queryFn: fetchEntities,
  });

  return (
    <AppLayout>
      <div className="space-y-8">
        <PageHeader
          title="Einheiten"
        />

        {isLoading && (
          <div className="flex items-center justify-center gap-2 py-12">
            <Loader2 className="h-5 w-5 animate-spin text-muted-foreground" />
            <span className="text-sm text-muted-foreground">Einheiten werden geladen...</span>
          </div>
        )}

        {!isLoading && entities && (
          <Card className="overflow-hidden">
            <CardContent className="p-0">
              <div className="px-4 py-2 text-xs text-muted-foreground sm:hidden">Horizontal wischen für alle Spalten</div>
              <div className="overflow-x-auto">
              <table className="w-full min-w-[560px] text-sm">
                <thead>
                  <tr className="border-b border-border bg-muted/40">
                    <th className="w-12 px-5 py-3 text-left font-medium" title="Primäre Einheit dieser Instanz">
                      Primär
                    </th>
                    <th className="px-5 py-3 text-left font-medium">Einheit</th>
                    <th className="px-5 py-3 text-left font-medium">Benutzer</th>
                    <th className="px-5 py-3 text-right font-medium w-20">Aktionen</th>
                  </tr>
                </thead>
                <tbody>
                  {entities.map((e) => (
                    <EntityRow key={e.id} entity={e} />
                  ))}
                </tbody>
              </table>
              </div>
            </CardContent>
          </Card>
        )}
      </div>
    </AppLayout>
  );
}
