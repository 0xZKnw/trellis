#pragma once
#include "prepared_metal.h"
#include "mlx/fast.h"
#include <array>
#include <memory>
#include <string_view>

namespace mlxl3 {
// This state is scoped to one thread building an ordinary, single-row graph.
// No mutable MLX arrays or bindings are shared across steps.
inline thread_local unsigned char sc_mode = 255;
inline thread_local std::array<uint64_t, 4> sc_counts{};

struct ScFactory {
  using Dimensions = std::array<int32_t, 3>;
  struct Last {
    std::shared_ptr<pmx::Primitive> primitive;
    std::vector<pmx::Shape> shapes;
    std::vector<pmx::Dtype> types;
    std::vector<pmx::Shape> output;
    std::vector<pmx::Dtype> out_types;
    Dimensions grid, group;

    bool matches(const std::vector<pmx::array>& args, const std::vector<pmx::Shape>& dst,
                 const std::vector<pmx::Dtype>& dtypes, Dimensions g, Dimensions tg) const {
      if (grid != g || group != tg || output != dst || out_types != dtypes ||
          args.size() != shapes.size() ||
          primitive->stream() != pmx::default_stream(pmx::Device::gpu)) return false;
      for (size_t i = 0; i < args.size(); ++i)
        if (shapes[i] != args[i].shape() || types[i] != args[i].dtype()) return false;
      return true;
    }
  };
  pmx::fast::CustomKernelFunction make;
  const bool eligible;
  std::unique_ptr<Last> last;

  ScFactory(pmx::fast::CustomKernelFunction function, std::string_view name)
      : make(std::move(function)), eligible(name.starts_with("nemo_")) {}

  std::vector<pmx::array> run(const std::vector<pmx::array>& args,
                              std::vector<pmx::Shape> shapes, const std::vector<pmx::Dtype>& types,
                              const int32_t* grid, const int32_t* group) {
    if (!grid || !group || shapes.empty() || shapes.size() != types.size())
      throw std::invalid_argument("invalid dispatch");
    const Dimensions g{grid[0],grid[1],grid[2]}, t{group[0],group[1],group[2]};
    for (size_t i = 0; i < 3; ++i)
      if (g[i] <= 0 || t[i] <= 0) throw std::invalid_argument("invalid kernel dimensions");
    const auto fresh = [&] {
      return make(args,shapes,types,{g[0],g[1],g[2]},{t[0],t[1],t[2]}, {}, {}, false, {});
    };
    if (!eligible || sc_mode != 2) return fresh();
    ++sc_counts[0];
    if (last && last->matches(args,shapes,types,g,t)) {
      ++sc_counts[1];
      return pmx::array::make_arrays(std::move(shapes),types,last->primitive,args);
    }
    auto result = fresh();
    if (result.size() != types.size() || !result.front().has_primitive() ||
        std::strcmp(result.front().primitive().name(), "CustomKernel") != 0)
      throw std::invalid_argument("expected the MLX CustomKernel factory");
    std::shared_ptr<PreparedMetalPlan> plan;
    prepare_metal(result,plan,types,grid,group);
    auto next = std::make_unique<Last>();
    next->primitive = result.front().primitive_ptr();
    next->output = std::move(shapes);
    next->out_types = types;
    next->grid = g;
    next->group = t;
    for (const auto& a : args) {
      next->shapes.push_back(a.shape());
      next->types.push_back(a.dtype());
    }
    ++sc_counts[2];
    sc_counts[3] += bool(last);
    last = std::move(next);
    return result;
  }
};
} // namespace mlxl3
