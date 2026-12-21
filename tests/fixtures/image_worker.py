"""MLX and MFlux doubles for the Studio CLI boundary."""

import importlib.util
import math
import os
import sys
import tempfile
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import Mock, patch


class Worker:
    def __init__(self, stack):
        self.enterContext = stack.enter_context
        path = Path(__file__).resolve().parents[2] / "apps/MLXL3Studio/Resources/Image21/render.py"
        spec = importlib.util.spec_from_file_location("studio_render", path)
        self.worker = importlib.util.module_from_spec(spec)
        self.core = Mock()
        self.core.device_info.return_value = {"device_name": "Apple M5"}
        self.core.isfinite.side_effect = lambda tensor: [math.isfinite(x) for x in tensor.values]
        self.core.all.side_effect = lambda values: SimpleNamespace(item=lambda: all(values))
        self.saver = Mock()
        modules = {
            "mlx": SimpleNamespace(core=self.core, nn=SimpleNamespace(Module=object)),
            "mlx.core": self.core,
            "mlx.utils": SimpleNamespace(tree_flatten=Mock()),
            "mflux.callbacks.instances.memory_saver": SimpleNamespace(MemorySaver=self.saver),
        }
        self.enterContext(patch.dict(sys.modules, modules))
        spec.loader.exec_module(self.worker)
        self.enterContext(
            patch.object(self.worker.platform, "mac_ver", return_value=("26.3", (), ""))
        )
        self.enterContext(patch.dict(os.environ))
        os.environ.pop("MLXL3_DISABLE_TENSOR_OPS", None)
        self.root = Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.model = Mock()
        self.actual_build = self.worker.build
        self.build = self.enterContext(patch.object(self.worker, "build", return_value=self.model))
        self.build_editor = self.enterContext(
            patch.object(self.worker, "build_editor", return_value=self.model)
        )
        self.image = Mock(size=(512, 512))
        self.latent = self.tensor([0.25, -1.0])
        self.pixels = self.tensor([0.0, 0.75])
        self.decode = Mock(side_effect=lambda _: self.pixels)
        self.model.vae.decode = self.decode

        def generate(**kwargs):
            self.saver.assert_called_once_with(
                self.model, keep_transformer=False, cache_limit_bytes=None
            )
            self.model.callbacks.register.assert_called_once_with(self.saver.return_value)
            assert self.model.vae.decode(self.latent) is self.pixels
            return SimpleNamespace(image=self.image)

        self.model.generate_image.side_effect = generate

    @staticmethod
    def tensor(values):
        return SimpleNamespace(size=len(values), values=values)

    def run_worker(self, *extra):
        output = self.root / "result.png"
        args = [
            "render",
            "--model",
            str(self.root),
            "--prompt",
            "oak",
            "--seed",
            "371",
            "--output",
            str(output),
        ]
        with patch.object(sys, "argv", args + list(extra)):
            self.worker.main()
        return output

    def editor(self):
        local_weights = SimpleNamespace(
            components={"text_encoder": {"language": object()}},
            meta_data=SimpleNamespace(quantization_level=4),
        )
        language_value, vision_value = object(), object()
        self.worker.tree_flatten.return_value = [("layers.0.weight", language_value)]
        load = Mock(return_value=local_weights)
        apply = Mock(return_value=4)
        init = Mock()
        local_component = SimpleNamespace(name="text_encoder")
        edit_component = SimpleNamespace(name="text_encoder")
        local_definition = Mock()
        local_definition.get_components.return_value = [local_component]
        edit_definition = Mock()
        edit_definition.get_components.return_value = [edit_component]
        flatten = Mock(return_value={"whole": "tree"})
        modules = {
            "mlx.utils": SimpleNamespace(tree_unflatten=flatten),
            "mflux.models.common.weights.loading.weight_applier": SimpleNamespace(
                WeightApplier=SimpleNamespace(apply_and_quantize_single=apply)
            ),
            "mflux.models.common.weights.loading.weight_loader": SimpleNamespace(
                WeightLoader=SimpleNamespace(load_single_local=load)
            ),
            "mflux.models.qwen21.qwen21_initializer": SimpleNamespace(Qwen21Initializer=init),
            "mflux.models.qwen21.weights.qwen21_weight_definition": SimpleNamespace(
                Qwen21WeightDefinition=local_definition
            ),
            "mflux.models.qwen21.weights.qwen_image21_weight_definition": SimpleNamespace(
                QwenImage21WeightDefinition=edit_definition
            ),
        }
        vision_path = self.root / "vision.safetensors"
        return (
            modules,
            apply,
            init,
            local_component,
            edit_component,
            edit_definition,
            load,
            flatten,
            language_value,
            vision_value,
            vision_path,
            local_weights,
        )

    def scheduler(self):
        config = Mock()
        init = Mock()

        class ImageModel:
            transformer = object()

        modules = {
            "huggingface_hub": SimpleNamespace(snapshot_download=Mock(return_value=str(self.root))),
            "mflux.models.common.compute_precision": SimpleNamespace(ComputePrecision=Mock()),
            "mflux.models.common.config": SimpleNamespace(ModelConfig=config),
            "mflux.models.qwen21.qwen21_initializer": SimpleNamespace(Qwen21Initializer=init),
            "mflux.models.qwen21.variants.txt2img.qwen_image_21": SimpleNamespace(
                QwenImage21=ImageModel
            ),
            "mflux.models.qwen21.weights.qwen21_weight_definition": SimpleNamespace(
                Qwen21WeightDefinition=object
            ),
        }
        return modules, config, init
