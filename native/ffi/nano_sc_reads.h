#pragma once

#include "disk_reader.h"
#include "nano_sc_layout.h"

namespace mlxl3 {
// One private, contiguous destination per read. No MLX calls
// on workers. read_disk_records returns (or throws) only after every writer
// has stopped, including when a file shrinks after range validation.
class ScReads final {
 public:
  using Notify = void (*)(void*) noexcept;
  explicit ScReads(std::vector<DiskRead> reads, DiskSchedule schedule, Notify notify,
                   void* context, unsigned test_delay_us = 0)
      : reads_(std::move(reads)), schedule_(schedule), notify_(notify),
        context_(context), delay_(test_delay_us) {
    if (reads_.size() > 20 || delay_ > 200000)
      throw std::invalid_argument("invalid SC group");
    validate_disk_reads(reads_);
    for (const auto& read : reads_) {
      if (read.destinations.size() != 1)
        throw std::invalid_argument("expected one segment per expert");
      // preadv advances the original iovec, even on an eventual error.
      originals_.push_back(read.destinations.front());
    }
    done_ = dispatch_group_create();
    if (!done_) throw std::bad_alloc();
    dispatch_group_async_f(done_, dispatch_get_global_queue(QOS_CLASS_USER_INITIATED, 0),
                           this, &run);
  }
  ScReads(const ScReads&) = delete;
  ScReads& operator=(const ScReads&) = delete;
  ~ScReads() {
    join();
    dispatch_release(done_);
  }
  void finish() {
    join();
    if (error_) std::rethrow_exception(error_);
  }
  bool pending() const {
    return dispatch_group_wait(done_, DISPATCH_TIME_NOW) != 0;
  }

 private:
  void join() const noexcept {
    dispatch_group_wait(done_, DISPATCH_TIME_FOREVER);
  }
  static void run(void* opaque) noexcept {
    auto& batch = *static_cast<ScReads*>(opaque);
    if (batch.delay_) ::usleep(batch.delay_);
    try {
      read_disk_records(batch.reads_, 4, nullptr, batch.schedule_);
    } catch (...) {
      batch.error_ = std::current_exception();
      // A wait may already have been encoded. Initialize all slots first
      // and release the GPU, then report the failure to the owner on join.
      for (auto v : batch.originals_) std::memset(v.iov_base, 0, v.iov_len);
    }
    if (batch.notify_) batch.notify_(batch.context_);
  }
  std::vector<DiskRead> reads_;
  std::vector<iovec> originals_;
  const DiskSchedule schedule_;
  const Notify notify_;
  void* const context_;
  const unsigned delay_;
  std::exception_ptr error_;
  dispatch_group_t done_;
};
}  // namespace mlxl3
