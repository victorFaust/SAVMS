import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { I18nProvider } from "@/lib/i18n";
import { StatusBadge, TextField } from "@/components/ui";

describe("TextField", () => {
  it("links its label and error message for screen readers", () => {
    render(
      <I18nProvider>
        <TextField label="Email" error="Enter a valid email address." />
      </I18nProvider>,
    );
    const input = screen.getByLabelText("Email");
    expect(input).toHaveAttribute("aria-invalid", "true");
    expect(input).toHaveAccessibleDescription("Enter a valid email address.");
  });
});

describe("StatusBadge", () => {
  it("conveys status with text, not colour alone", () => {
    render(<StatusBadge tone="good">Active</StatusBadge>);
    expect(screen.getByText("Active")).toBeVisible();
  });
});
