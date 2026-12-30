import { useState } from "react";
import { useNavigate } from "@tanstack/react-router";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { AppLayout } from "@/components/AppLayout";
import { PageHeader } from "@/components/PageHeader";
import { VehicleFormFields } from "@/components/admin/VehicleFormFields";
import {
  EMPTY_VEHICLE_FORM,
  vehicleInput,
  type VehicleFormValues,
} from "@/lib/vehicle-form";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  createVehicle,
  fetchVehicles,
  vehicleKeys,
  type VehicleSource,
} from "@/lib/admin-api";
import { fetchMe } from "@/lib/auth";
import { VEHICLES_MANAGE_PERMISSION } from "@/lib/route-guards";
import { Car, Loader2, Plus } from "lucide-react";

export function VehicleSourceBadge({ source }: { source: VehicleSource }) {
  return source === "manual" ? (
    <Badge variant="info">Manuell</Badge>
  ) : (
    <Badge variant="secondary">Roster</Badge>
  );
}

function CreateVehicleDialog({
  open,
  onOpenChange,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const [values, setValues] = useState<VehicleFormValues>(EMPTY_VEHICLE_FORM);
  const navigate = useNavigate();
  const queryClient = useQueryClient();

  // On an error (e.g. 409 "Name bereits vergeben") the dialog stays open with the input kept.
  const createMut = useMutation({
    mutationFn: () => {
      if (!values.name.trim()) throw new Error("Name erforderlich");
      return createVehicle(vehicleInput(values));
    },
    onSuccess: (vehicle) => {
      void queryClient.invalidateQueries({ queryKey: vehicleKeys.all });
      queryClient.setQueryData(vehicleKeys.detail(vehicle.id), vehicle);
      onOpenChange(false);
      setValues(EMPTY_VEHICLE_FORM);
      void navigate({ to: "/admin/vehicles/$id", params: { id: vehicle.id } });
    },
  });

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-h-[90vh] overflow-y-auto sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>Fahrzeug anlegen</DialogTitle>
        </DialogHeader>
        <form
          className="space-y-4"
          onSubmit={(e) => {
            e.preventDefault();
            createMut.mutate();
          }}
        >
          <VehicleFormFields
            idPrefix="vehicle-create"
            values={values}
            onChange={setValues}
          />
          {createMut.isError ? (
            <p className="text-sm text-destructive" role="alert">
              {createMut.error instanceof Error
                ? createMut.error.message
                : "Fehler"}
            </p>
          ) : null}
          <div className="flex justify-end gap-2">
            <DialogClose asChild>
              <Button type="button" variant="outline">
                Abbrechen
              </Button>
            </DialogClose>
            <Button type="submit" disabled={createMut.isPending}>
              {createMut.isPending && (
                <Loader2 className="mr-2 h-4 w-4 animate-spin" />
              )}
              Anlegen
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  );
}

export function AdminVehiclesPage() {
  const navigate = useNavigate();
  const [createOpen, setCreateOpen] = useState(false);

  const {
    data: vehicles = [],
    isLoading,
    error,
  } = useQuery({
    queryKey: vehicleKeys.all,
    queryFn: fetchVehicles,
  });
  const { data: me } = useQuery({ queryKey: ["me"], queryFn: fetchMe });
  const canManage =
    me?.permissions?.includes(VEHICLES_MANAGE_PERMISSION) ?? false;

  const createButton = canManage ? (
    <Button onClick={() => setCreateOpen(true)}>
      <Plus className="mr-2 h-4 w-4" />
      Fahrzeug anlegen
    </Button>
  ) : null;

  return (
    <AppLayout>
      <div className="space-y-6">
        <PageHeader
          title="Fahrzeuge"
          action={createButton}
        />

        {isLoading ? (
          <div className="flex items-center gap-2 text-muted-foreground">
            <Loader2 className="h-5 w-5 animate-spin" />
            Laden …
          </div>
        ) : error ? (
          <p className="text-destructive">
            {error instanceof Error ? error.message : "Fehler"}
          </p>
        ) : vehicles.length === 0 ? (
          <Card>
            <CardContent className="flex flex-col items-center gap-3 px-4 py-10 text-center">
              <Car className="h-8 w-8 text-muted-foreground" />
              <p className="text-muted-foreground">
                Noch keine Fahrzeuge vorhanden.
              </p>
              {createButton}
            </CardContent>
          </Card>
        ) : (
          <Card className="overflow-hidden">
            <CardContent className="overflow-x-auto p-0">
              <table className="w-full text-sm">
                <thead className="bg-muted/50">
                  <tr>
                    <th className="px-4 py-3 text-left font-medium">Name</th>
                    <th className="px-4 py-3 text-left font-medium">
                      Fahrzeug
                    </th>
                    <th className="px-4 py-3 text-left font-medium">
                      Kennzeichen
                    </th>
                    <th className="px-4 py-3 text-left font-medium">Typ</th>
                    <th className="px-4 py-3 text-left font-medium">Entity</th>
                    <th className="px-4 py-3 text-left font-medium">
                      Backup-Gruppe
                    </th>
                    <th className="px-4 py-3 text-left font-medium">Quelle</th>
                  </tr>
                </thead>
                <tbody>
                  {vehicles.map((vehicle) => (
                    <tr
                      key={vehicle.id}
                      className="cursor-pointer border-t border-border hover:bg-muted/40"
                      onClick={() =>
                        void navigate({
                          to: "/admin/vehicles/$id",
                          params: { id: vehicle.id },
                        })
                      }
                    >
                      <td className="px-4 py-3 font-medium">{vehicle.name}</td>
                      <td className="px-4 py-3">
                        {vehicle.vehicleName ?? "—"}
                      </td>
                      <td className="px-4 py-3">
                        {vehicle.vehicleRegistration ?? "—"}
                      </td>
                      <td className="px-4 py-3">
                        {vehicle.vehicleType ?? "—"}
                      </td>
                      <td className="px-4 py-3">{vehicle.entityName ?? "—"}</td>
                      <td className="px-4 py-3">
                        {vehicle.backupGroupName ?? "—"}
                      </td>
                      <td className="px-4 py-3">
                        <VehicleSourceBadge source={vehicle.source} />
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </CardContent>
          </Card>
        )}

        {canManage ? (
          <CreateVehicleDialog open={createOpen} onOpenChange={setCreateOpen} />
        ) : null}
      </div>
    </AppLayout>
  );
}
