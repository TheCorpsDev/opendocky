import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { keepChecking } from "./useUpdate";

const MINUTE = 60 * 1000;

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

test("controlla subito e poi ogni ora", async () => {
  const look = vi.fn(async () => true);
  const stop = keepChecking(look);
  expect(look).toHaveBeenCalledTimes(1);
  await vi.advanceTimersByTimeAsync(59 * MINUTE);
  expect(look).toHaveBeenCalledTimes(1);
  await vi.advanceTimersByTimeAsync(2 * MINUTE);
  expect(look).toHaveBeenCalledTimes(2);
  stop();
  await vi.advanceTimersByTimeAsync(180 * MINUTE);
  expect(look).toHaveBeenCalledTimes(2);
});

test("senza rete riprova ogni cinque minuti finché riesce", async () => {
  let online = false;
  const look = vi.fn(async () => online);
  const stop = keepChecking(look);
  await vi.advanceTimersByTimeAsync(11 * MINUTE);
  expect(look).toHaveBeenCalledTimes(3);
  online = true;
  await vi.advanceTimersByTimeAsync(5 * MINUTE);
  expect(look).toHaveBeenCalledTimes(4);
  // riuscito: si torna a uno all'ora
  await vi.advanceTimersByTimeAsync(58 * MINUTE);
  expect(look).toHaveBeenCalledTimes(4);
  stop();
});

test("fermato mentre aspetta la risposta non riparte", async () => {
  let answer = (_: boolean) => {};
  const look = vi.fn(() => new Promise<boolean>((done) => (answer = done)));
  const stop = keepChecking(look);
  stop();
  answer(true);
  await vi.advanceTimersByTimeAsync(180 * MINUTE);
  expect(look).toHaveBeenCalledTimes(1);
});
