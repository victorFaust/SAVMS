"use client";

import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { api, type Schemas } from "@/lib/api/client";
import { tenantKey, useSession } from "@/lib/session";

export type Department = Schemas["DepartmentView"];

export function useDepartments() {
  const { tenantId } = useSession();
  return useQuery({ queryKey: tenantKey(tenantId, "departments"), queryFn: () => api<Department[]>("/departments") });
}

export function useCreateDepartment() {
  const { tenantId } = useSession();
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (body: Schemas["CreateDepartmentRequest"]) => api<Department>("/departments", { method: "POST", body }),
    onSuccess: () => qc.invalidateQueries({ queryKey: tenantKey(tenantId, "departments") }),
  });
}

export function useUpdateDepartment() {
  const { tenantId } = useSession();
  const qc = useQueryClient();
  return useMutation({
    mutationFn: ({ id, ...body }: Schemas["UpdateDepartmentRequest"] & { id: string }) =>
      api<Department>(`/departments/${id}`, { method: "PATCH", body }),
    onSuccess: () => qc.invalidateQueries({ queryKey: tenantKey(tenantId, "departments") }),
  });
}
