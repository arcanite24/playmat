package org.mage.test.AI.basic;

import mage.game.SimulationInterruptedException;
import mage.player.ai.SimulationPool;
import org.junit.Assert;
import org.junit.Test;

import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;

/**
 * Verifies that AI lookahead searches cannot permanently starve the shared search pool when a simulation
 * ignores interruption, and that queue timeouts fail fast and drop cancelled tasks from the queue.
 */
public class SimulationPoolTest {

    @Test
    public void test_WedgedWorkerIsReplacedSoNextSearchRunsImmediately() throws Exception {
        SimulationPool pool = new SimulationPool(1, 2, 1_000L, 60L);
        CountDownLatch inStuckTask = new CountDownLatch(1);
        AtomicBoolean releaseStuck = new AtomicBoolean(false);
        CountDownLatch stuckExited = new CountDownLatch(1);
        try {
            SimulationPool.Result<Integer> wedged = pool.run(() -> {
                inStuckTask.countDown();
                // Simulate an uninterruptible CPU loop that ignores Thread.interrupt()
                long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(5);
                while (!releaseStuck.get() && System.nanoTime() < deadline) {
                    try {
                        Thread.sleep(10);
                    } catch (InterruptedException ignored) {
                        // intentionally ignored to simulate an uninterruptible simulation loop
                    }
                }
                stuckExited.countDown();
                return 1;
            }, 80L);

            Assert.assertEquals(SimulationPool.Status.THINK_TIMEOUT, wedged.getStatus());
            Assert.assertTrue("stuck worker must be detected as wedged", wedged.isWedged());
            Assert.assertNotNull(wedged.getWedgedThreadName());
            Assert.assertNotNull(wedged.getWedgedStackTrace());
            Assert.assertTrue(wedged.getWedgedStackTrace().length > 0);
            Assert.assertEquals(1, pool.getWedgedCount());

            // The replacement worker must run the next search immediately instead of waiting for queue timeout.
            long start = System.nanoTime();
            SimulationPool.Result<Integer> next = pool.run(() -> 42, 500L);
            long elapsedMs = TimeUnit.NANOSECONDS.toMillis(System.nanoTime() - start);
            Assert.assertEquals(SimulationPool.Status.OK, next.getStatus());
            Assert.assertEquals(Integer.valueOf(42), next.getValue());
            Assert.assertTrue("replacement worker should run promptly, took " + elapsedMs + "ms", elapsedMs < 500);

            // Once the wedged thread finally unwinds, the wedged count drops back to zero.
            releaseStuck.set(true);
            Assert.assertTrue(stuckExited.await(2, TimeUnit.SECONDS));
            long waitShrink = System.nanoTime() + TimeUnit.SECONDS.toNanos(1);
            while (pool.getWedgedCount() > 0 && System.nanoTime() < waitShrink) {
                Thread.sleep(10);
            }
            Assert.assertEquals(0, pool.getWedgedCount());
        } finally {
            releaseStuck.set(true);
            pool.shutdownNow();
        }
    }

    @Test
    public void test_QueueTimeoutFailsFastAndRemovesCancelledTask() throws Exception {
        // maxWedged = 0 so the single worker stays occupied and the second caller hits QUEUE_TIMEOUT
        SimulationPool pool = new SimulationPool(1, 0, 120L, 40L);
        CountDownLatch started = new CountDownLatch(1);
        CountDownLatch release = new CountDownLatch(1);
        Thread holder = new Thread(() -> {
            try {
                pool.run(() -> {
                    started.countDown();
                    release.await(5, TimeUnit.SECONDS);
                    return 0;
                }, 5_000L);
            } catch (Exception ignored) {
            }
        });
        holder.start();
        try {
            Assert.assertTrue(started.await(2, TimeUnit.SECONDS));
            long t0 = System.nanoTime();
            SimulationPool.Result<Integer> queued = pool.run(() -> 99, 500L, 120L);
            long elapsedMs = TimeUnit.NANOSECONDS.toMillis(System.nanoTime() - t0);

            Assert.assertEquals(SimulationPool.Status.QUEUE_TIMEOUT, queued.getStatus());
            Assert.assertTrue("queue timeout should fire near 120ms, took " + elapsedMs + "ms", elapsedMs < 1_000);
            Assert.assertEquals("cancelled task must be removed from queue", 0, pool.getQueueSize());
        } finally {
            release.countDown();
            holder.join(2_000);
            pool.shutdownNow();
        }
    }

    @Test
    public void test_InterruptibleTimeoutDoesNotCountAsWedged() throws Exception {
        SimulationPool pool = new SimulationPool(1, 2, 1_000L, 200L);
        try {
            SimulationPool.Result<Integer> timedOut = pool.run(() -> {
                while (!Thread.currentThread().isInterrupted()) {
                    try {
                        Thread.sleep(10);
                    } catch (InterruptedException e) {
                        Thread.currentThread().interrupt();
                        throw new SimulationInterruptedException();
                    }
                }
                throw new SimulationInterruptedException();
            }, 60L);

            Assert.assertEquals(SimulationPool.Status.THINK_TIMEOUT, timedOut.getStatus());
            Assert.assertFalse("interruptible search must not be counted as wedged", timedOut.isWedged());
            Assert.assertEquals(0, pool.getWedgedCount());
        } finally {
            pool.shutdownNow();
        }
    }
}
