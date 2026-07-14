import { expect, test } from "vitest";
import { getCliProxyStatus, startCliProxy } from "./cliproxy";

test("returns an explicitly unavailable browser preview status", async () => {
  const status = await getCliProxyStatus();

  expect(status.runtimeAvailable).toBe(false);
  expect(status.state).toBe("stopped");
  expect(status.baseUrl).toBe("http://127.0.0.1:8317/v1");
  expect(status.managementAvailable).toBe(false);
});

test("rejects process actions outside the Tauri runtime", async () => {
  await expect(startCliProxy()).rejects.toThrow("只能在 Veyxis 桌面应用中执行");
});
