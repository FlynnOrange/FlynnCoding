// @vitest-environment jsdom
import { act, renderHook } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { useLoadingProgressDialogState } from "./useLoadingProgressDialogState";

describe("useLoadingProgressDialogState", () => {
  it("never shows a visible dialog (v0.6: session creation runs without blocking UI)", () => {
    const { result } = renderHook(() => useLoadingProgressDialogState());

    // showLoadingProgressDialog returns a valid id but does not push a visible entry
    let requestId = "";
    act(() => {
      requestId = result.current.showLoadingProgressDialog({
        title: "test-title",
        message: "test-message",
      });
    });

    expect(typeof requestId).toBe("string");
    expect(requestId.length).toBeGreaterThan(0);
    expect(result.current.loadingProgressDialog).toBeNull();

    // hideLoadingProgressDialog is a safe no-op on the returned id
    act(() => {
      result.current.hideLoadingProgressDialog(requestId);
    });

    expect(result.current.loadingProgressDialog).toBeNull();

    // dismissLoadingProgressDialog is also a safe no-op
    act(() => {
      result.current.dismissLoadingProgressDialog();
    });

    expect(result.current.loadingProgressDialog).toBeNull();

    // A second show also produces no visible dialog
    act(() => {
      result.current.showLoadingProgressDialog({
        title: "second-title",
        message: "second-message",
      });
    });

    expect(result.current.loadingProgressDialog).toBeNull();
  });
});
