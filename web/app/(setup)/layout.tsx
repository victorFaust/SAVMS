"use client";

import { AuthGate } from "@/components/auth-gate";
import { LanguageSelect } from "@/components/language-select";

export default function SetupLayout({ children }: { children: React.ReactNode }) {
  return (
    <AuthGate mode="setup">
      <div className="flex min-h-screen flex-col">
        <header className="flex items-center justify-between px-6 py-4">
          <span className="text-lg font-bold text-brand-800">SAVMS</span>
          <LanguageSelect />
        </header>
        <main className="flex flex-1 justify-center px-4 pb-16 pt-4">
          <div className="w-full max-w-xl">{children}</div>
        </main>
      </div>
    </AuthGate>
  );
}
