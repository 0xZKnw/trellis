#define NS_PRIVATE_IMPLEMENTATION
#define MTL_PRIVATE_IMPLEMENTATION
#include "nano_reuse.h"
#include "mlx/ops.h"
#include "mlx/transforms.h"
#include <cassert>
#include <cmath>
#include <iostream>

namespace mx = mlx::core;
using mlxl3::sc_counts;
using mlxl3::sc_mode;
using mlxl3::ScFactory;

int main() {
  const std::string source =
      "uint i=thread_position_in_grid.x; if(i>=uint(x_shape[0]*x_shape[1])) return; "
      "a[i]=x[i]+w[i]+x_ndim+x_shape[1]+x_strides[1]; b[i]=x[i]*2-w[i];";
  auto build = [&](const char* name) {
    return ScFactory(mx::fast::metal_kernel(name, {"x","w"}, {"a","b"}, source),name);
  };
  std::vector<mx::array> pending;
  std::vector<std::vector<float>> expected;
  for (int mode : {255,2}) {
    sc_mode = mode;
    sc_counts.fill(0);
    auto op = build("nemo_factory_binding");
    for (int rows : {1,2,4,8,16,32}) {
      for (auto type : {mx::float16, mx::float32}) {
        for (int v = 0; v < 6; ++v) {
          std::vector<float> data(2*rows), weights(2*rows);
          for (int j = 0; j < 2*rows; ++j) {
            data[j] = float(j-32+19*v)/4;
            weights[j] = float(v*7-j)/8;
          }
          auto x = mx::array(data.data(),{rows,2});
          auto w = mx::array(weights.data(),{rows,2});
          if (v%2) x = mx::transpose(mx::reshape(x,{2,rows}));
          if (v%3) w = mx::transpose(mx::reshape(w,{2,rows}));
          std::vector<mx::array> args{mx::astype(x,type),mx::astype(w,type)};
          int32_t grid[3]{2*rows,1,1}, group[3]{32,1,1};
          auto actual = op.run(args,{{rows,2},{rows,2}},{type,type},grid,group);
          assert(actual.size()==2);
          assert(std::string(actual[0].primitive().name()) ==
                 (mode==2 ? "MLXL3PreparedMetal" : "CustomKernel"));
          for (size_t j=0; j<2; ++j) {
            assert(actual[j].size()==data.size() && actual[j].dtype()==type);
            assert(actual[j].shape()==mx::Shape({rows,2}));
            assert(actual[j].inputs()[0].id()==args[0].id());
            assert(actual[j].inputs()[1].id()==args[1].id());
            pending.push_back(actual[j]);
            std::vector<float> oracle;
            for (int i=0; i<rows*2; ++i) {
              const float a=data[v%2 ? (i%2)*rows+i/2 : i];
              const float b=weights[v%3 ? (i%2)*rows+i/2 : i];
              oracle.push_back(j==0 ? a+b+5 : a*2-b);
            }
            expected.push_back(std::move(oracle));
          }
        }
      }
    }
    assert(sc_counts[0]==(mode==2?72:0) && sc_counts[1]==(mode==2?60:0));
    assert(sc_counts[2]==(mode==2?12:0) && sc_counts[3]==(mode==2?11:0));
    assert(bool(op.last)==(mode==2));
  }
  // Evaluate after releasing factories and both replacement plans.
  for (size_t i = pending.size(); i-- > 0;) {
    auto value=mx::astype(pending[i],mx::float32);
    value.eval();
    assert(value.size()==expected[i].size());
    for (size_t j=0; j<value.size(); ++j)
      assert(std::isfinite(value.data<float>()[j]) && value.data<float>()[j]==expected[i][j]);
  }
  assert(expected.size()==288);
  auto scalar = ScFactory(mx::fast::metal_kernel("nemo_scalar",{"x"},{"y"},"y[0]=x+3;"),"nemo_scalar");
  int32_t grid[3]{1,1,1}, group[3]{1,1,1};
  for (int mode : {255,2}) {
    sc_mode=mode;
    for (float a : {1.f,2.f,-5.f}) {
      auto out=scalar.run({mx::array(a)},{{1}},{mx::float32},grid,group);
      assert(out[0].item<float>()==a+3);
    }
    for (auto d : {-1,0}) {
      int32_t bad[3]{1,d,1};
      bool rejected=false;
      try { scalar.run({mx::array(2.f)},{{1}},{mx::float32},grid,bad); }
      catch(const std::invalid_argument&) { rejected=true; }
      assert(rejected);
    }
  }
  auto call = [&](int32_t g,int32_t t,mx::Shape shape, mx::Dtype type) {
    int32_t g3[3]{g,1,1},t3[3]{t,1,1};
    // Checks signature changes on lazy graphs without dispatching a bad grid.
    auto result=scalar.run({mx::array(1.f)},{shape},{type},g3,t3);
    assert(result.front().shape()==shape && result.front().dtype()==type);
  };
  sc_counts.fill(0);
  call(1,1,{1},mx::float32);
  call(1,2,{1},mx::float32);
  call(2,2,{1},mx::float32);
  call(2,2,{1,1},mx::float32);
  call(2,2,{1,1},mx::float16);
  call(2,2,{1,1},mx::float16);
  {
    mx::StreamContext guard(mx::new_stream(mx::Device::gpu));
    call(2,2,{1,1},mx::float16);
  }
  call(2,2,{1,1},mx::float16);
  assert((sc_counts==std::array<uint64_t,4>{8,2,6,6}));
  auto other = build("control_other");
  auto a=mx::array({1.f,2.f,3.f,4.f},{2,2});
  other.run({a,a},{{2,2},{2,2}},{mx::float32,mx::float32},grid,group);
  assert(!other.last);
  sc_mode=255;
  call(2,2,{1,1},mx::float16);
  assert(sc_counts[0]==8);
  std::cout << "REUSE quality=144 outputs=288 scalar=6 invalid=4 signature=8 exact=true\n";
}
