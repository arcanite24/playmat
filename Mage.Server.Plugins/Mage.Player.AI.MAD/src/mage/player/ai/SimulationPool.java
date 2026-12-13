package mage.player.ai;

import mage.game.SimulationInterruptedException;
import mage.util.ThreadUtils;
import mage.util.XmageThreadFactory;

import java.util.concurrent.*;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicReference;

/**
 * Shared thread pool for AI lookahead searches.
 * <p>
 * Normally runs up to {@code baseThreads} searches at once. If a simulation ignores interrupt and
 * wedges a worker thread past its think limit, the pool captures that thread's stack trace and
 * replaces the lost slot (up to {@code maxWedged} extra slots) so other AI games on the server keep
 * running instead of stalling on a full queue. If the wedged thread eventually finishes, the pool
 * shrinks back to {@code baseThreads}.
 */
public final class SimulationPool {

    public enum Status {
        OK,
        QUEUE_TIMEOUT,
        THINK_TIMEOUT
    }

    public static final class Result<T> {
        private final Status status;
        private final T value;
        private final boolean wedged;
        private final String wedgedThreadName;
        private final StackTraceElement[] wedgedStackTrace;
        private final String poolSummary;

        private Result(Status status, T value, boolean wedged, String wedgedThreadName,
                       StackTraceElement[] wedgedStackTrace, String poolSummary) {
            this.status = status;
            this.value = value;
            this.wedged = wedged;
            this.wedgedThreadName = wedgedThreadName;
            this.wedgedStackTrace = wedgedStackTrace;
            this.poolSummary = poolSummary;
        }

        static <T> Result<T> ok(T value) {
            return new Result<>(Status.OK, value, false, null, null, null);
        }

        static <T> Result<T> queueTimeout(String poolSummary) {
            return new Result<>(Status.QUEUE_TIMEOUT, null, false, null, null, poolSummary);
        }

        static <T> Result<T> thinkTimeout(boolean wedged, String wedgedThreadName,
                                          StackTraceElement[] wedgedStackTrace, String poolSummary) {
            return new Result<>(Status.THINK_TIMEOUT, null, wedged, wedgedThreadName, wedgedStackTrace, poolSummary);
        }

        public Status getStatus() {
            return status;
        }

        public T getValue() {
            return value;
        }

        public boolean isWedged() {
            return wedged;
        }

        public String getWedgedThreadName() {
            return wedgedThreadName;
        }

        public StackTraceElement[] getWedgedStackTrace() {
            return wedgedStackTrace;
        }

        public String getPoolSummary() {
            return poolSummary;
        }
    }

    private final int baseThreads;
    private final int maxWedged;
    private final long defaultQueueWaitMs;
    private final long cancelGraceMs;
    private final ThreadPoolExecutor executor;
    private final Object poolLock = new Object();
    private int wedgedCount = 0;

    public SimulationPool(int baseThreads, int maxWedged, long defaultQueueWaitMs, long cancelGraceMs) {
        this.baseThreads = Math.max(1, baseThreads);
        this.maxWedged = Math.max(0, maxWedged);
        this.defaultQueueWaitMs = Math.max(100L, defaultQueueWaitMs);
        this.cancelGraceMs = Math.max(10L, cancelGraceMs);
        this.executor = new ThreadPoolExecutor(
                this.baseThreads,
                this.baseThreads,
                30L,
                TimeUnit.SECONDS,
                new LinkedBlockingQueue<>(),
                new XmageThreadFactory(ThreadUtils.THREAD_PREFIX_AI_SIMULATION_MAD)
        );
    }

    public <T> Result<T> run(Callable<T> work, long thinkTimeoutMs) throws ExecutionException, InterruptedException {
        return run(work, thinkTimeoutMs, defaultQueueWaitMs);
    }

    public <T> Result<T> run(Callable<T> work, long thinkTimeoutMs, long queueWaitMs)
            throws ExecutionException, InterruptedException {
        CountDownLatch started = new CountDownLatch(1);
        CountDownLatch finished = new CountDownLatch(1);
        AtomicReference<Thread> workerThread = new AtomicReference<>();
        AtomicBoolean countedWedged = new AtomicBoolean(false);

        FutureTask<T> task = new FutureTask<>(() -> {
            workerThread.set(Thread.currentThread());
            started.countDown();
            try {
                return work.call();
            } finally {
                workerThread.set(null);
                finished.countDown();
                if (countedWedged.compareAndSet(true, false)) {
                    releaseWedgedSlot();
                }
            }
        });

        executor.execute(task);
        try {
            if (!started.await(queueWaitMs, TimeUnit.MILLISECONDS)) {
                task.cancel(true);
                executor.remove(task);
                executor.purge();
                // Handle the narrow race where the task started just as await returned false.
                if (started.getCount() == 0) {
                    handleCancellation(finished, workerThread, countedWedged);
                }
                return Result.queueTimeout(poolSummary());
            }

            T value = task.get(thinkTimeoutMs, TimeUnit.MILLISECONDS);
            return Result.ok(value);
        } catch (TimeoutException e) {
            task.cancel(true);
            return handleCancellation(finished, workerThread, countedWedged);
        } catch (ExecutionException e) {
            if (isSimulationInterrupted(e.getCause())) {
                return Result.thinkTimeout(false, null, null, poolSummary());
            }
            throw e;
        } catch (InterruptedException e) {
            task.cancel(true);
            executor.remove(task);
            executor.purge();
            throw e;
        }
    }

    private <T> Result<T> handleCancellation(CountDownLatch finished,
                                             AtomicReference<Thread> workerThread,
                                             AtomicBoolean countedWedged) {
        boolean stopped;
        try {
            stopped = finished.await(cancelGraceMs, TimeUnit.MILLISECONDS);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            stopped = finished.getCount() == 0;
        }
        if (stopped) {
            return Result.thinkTimeout(false, null, null, poolSummary());
        }

        Thread stuck = workerThread.get();
        String threadName = stuck != null ? stuck.getName() : null;
        StackTraceElement[] trace = stuck != null ? stuck.getStackTrace() : null;

        claimWedgedSlot(finished, countedWedged);
        return Result.thinkTimeout(true, threadName, trace, poolSummary());
    }

    private void claimWedgedSlot(CountDownLatch finished, AtomicBoolean countedWedged) {
        synchronized (poolLock) {
            if (finished.getCount() == 0 || wedgedCount >= maxWedged) {
                return;
            }
            if (!countedWedged.compareAndSet(false, true)) {
                return;
            }
            wedgedCount++;
            int target = baseThreads + wedgedCount;
            executor.setMaximumPoolSize(target);
            executor.setCorePoolSize(target);
        }
        // If the worker unwound right as we claimed a slot, hand the slot back immediately.
        if (finished.getCount() == 0 && countedWedged.compareAndSet(true, false)) {
            releaseWedgedSlot();
        }
    }

    private void releaseWedgedSlot() {
        synchronized (poolLock) {
            if (wedgedCount <= 0) {
                return;
            }
            wedgedCount--;
            int target = baseThreads + wedgedCount;
            executor.setCorePoolSize(target);
            executor.setMaximumPoolSize(target);
        }
    }

    public int getWedgedCount() {
        synchronized (poolLock) {
            return wedgedCount;
        }
    }

    public int getQueueSize() {
        return executor.getQueue().size();
    }

    public String poolSummary() {
        int wedged = getWedgedCount();
        return String.format("pool=%d/%d, active=%d, wedged=%d/%d, queued=%d",
                executor.getPoolSize(),
                executor.getMaximumPoolSize(),
                executor.getActiveCount(),
                wedged,
                maxWedged,
                executor.getQueue().size());
    }

    public void shutdownNow() {
        executor.shutdownNow();
    }

    static boolean isSimulationInterrupted(Throwable cause) {
        Throwable cur = cause;
        int depth = 0;
        while (cur != null && depth++ < 16) {
            if (cur instanceof SimulationInterruptedException) {
                return true;
            }
            cur = cur.getCause();
        }
        return false;
    }

    public static String formatStackTrace(StackTraceElement[] trace, int maxFrames) {
        if (trace == null || trace.length == 0) {
            return "(no stack trace)";
        }
        StringBuilder sb = new StringBuilder();
        int limit = Math.min(trace.length, maxFrames);
        for (int i = 0; i < limit; i++) {
            if (i > 0) {
                sb.append("\n");
            }
            sb.append("   at ").append(trace[i]);
        }
        if (trace.length > limit) {
            sb.append("\n   ... ").append(trace.length - limit).append(" more");
        }
        return sb.toString();
    }
}
