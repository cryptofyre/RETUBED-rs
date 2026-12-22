"""Unit tests for PC PhysX solver upgrade in recomp/player/game_settings.py."""
import copy
import inspect
import os
import sys
import types
import unittest
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
GAME_SETTINGS_PATH = os.path.normpath(os.path.join(HERE, '..', 'player', 'game_settings.py'))


def _load_game_settings():
    """Load game_settings.py without requiring UnityPy for pure-dict helper tests."""
    had_unitypy = 'UnityPy' in sys.modules
    prev_unitypy = sys.modules.get('UnityPy')
    if not had_unitypy:
        try:
            import UnityPy  # noqa: F401
        except ImportError:
            stub = types.SimpleNamespace(config=types.SimpleNamespace(FALLBACK_UNITY_VERSION=None))
            sys.modules['UnityPy'] = stub
    try:
        import importlib.util
        spec = importlib.util.spec_from_file_location('_game_settings_pc_physics_test', GAME_SETTINGS_PATH)
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
        return mod
    finally:
        if not had_unitypy and prev_unitypy is None and isinstance(sys.modules.get('UnityPy'), types.SimpleNamespace):
            del sys.modules['UnityPy']


G = _load_game_settings()


class PcPhysicsSolverTests(unittest.TestCase):
    def test_ensure_pc_solver_upgrades_pgs_to_tgs(self):
        phys = {'m_SolverType': 0, 'm_DefaultSolverIterations': 6}
        self.assertTrue(G.ensure_pc_solver(phys))
        self.assertEqual(phys['m_SolverType'], 1)
        self.assertEqual(phys['m_DefaultSolverIterations'], 6)

    def test_ensure_pc_solver_idempotent_on_tgs(self):
        phys = {'m_SolverType': 1}
        self.assertFalse(G.ensure_pc_solver(phys))
        self.assertEqual(phys['m_SolverType'], 1)

    def test_ensure_pc_solver_noop_when_field_absent(self):
        phys = {'m_DefaultSolverIterations': 6}
        self.assertFalse(G.ensure_pc_solver(phys))
        self.assertNotIn('m_SolverType', phys)

    def test_neutral_defaults_remain_unmodified(self):
        before = copy.deepcopy(G.NEUTRAL)
        sample = copy.deepcopy(G.NEUTRAL['PhysicsManager'])
        sample['m_SolverType'] = 0
        self.assertTrue(G.ensure_pc_solver(sample))
        self.assertEqual(G.NEUTRAL, before)

    def test_apply_defaults_to_quest_pgs(self):
        sig = inspect.signature(G.apply)
        self.assertIs(sig.parameters['pc_solver'].default, False)

    def test_cli_neutral_passes_pc_solver_false(self):
        with mock.patch.object(sys, 'argv', ['game_settings.py', 'neutral', 'dummy_data']), \
             mock.patch.object(G, 'apply', return_value=['PhysicsManager']) as mock_apply:
            G.main()
            mock_apply.assert_called_once()
            self.assertIs(mock_apply.call_args.kwargs.get('pc_solver'), False)


if __name__ == '__main__':
    unittest.main()
