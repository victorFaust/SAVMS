"use client";

import { usePathname, useRouter } from "next/navigation";
import { useEffect } from "react";
import { ApiError } from "@/lib/api/client";
import { can } from "@/lib/auth/permissions";
import { SessionProvider, useMeQuery, type Me } from "@/lib/session";
import { ErrorAlert, PageLoading } from "@/components/ui";

/** Where a signed-in user must go before using the app, if anywhere. */
export function requiredDetour(me: Me): string | null {
  if (me.mfa_enrolment_required) return "/setup/mfa";
  if (!me.tenant.onboarding_completed && can(me.permissions, "tenant.settings.manage")) return "/setup/onboarding";
  return null;
}

/**
 * Loads the session and routes the user:
 * - not signed in → /login; signed in but MFA code pending → /mfa
 * - mode "app": privileged user without MFA → /setup/mfa; new tenant → /setup/onboarding
 */
export function AuthGate({ mode, children }: { mode: "app" | "setup"; children: React.ReactNode }) {
  const router = useRouter();
  const pathname = usePathname();
  const me = useMeQuery();

  const authError = me.error instanceof ApiError && me.error.status === 401 ? me.error : null;
  const detour = me.data && mode === "app" ? requiredDetour(me.data) : null;

  useEffect(() => {
    if (authError) {
      router.replace(authError.code === "mfa_required" ? "/mfa" : `/login?next=${encodeURIComponent(pathname)}`);
    } else if (detour && detour !== pathname) {
      router.replace(detour);
    }
  }, [authError, detour, pathname, router]);

  if (me.error && !authError) {
    return (
      <div className="mx-auto max-w-md p-8">
        <ErrorAlert error={me.error} onRetry={() => me.refetch()} />
      </div>
    );
  }
  if (!me.data || authError || detour) return <PageLoading />;
  return <SessionProvider me={me.data}>{children}</SessionProvider>;
}
