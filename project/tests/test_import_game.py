import hashlib, sys, tempfile, unittest, zipfile
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from import_game import import_game
class ImportTests(unittest.TestCase):
    def setUp(self):
        self.temp=tempfile.TemporaryDirectory();self.root=Path(self.temp.name);self.z=self.root/'game.zip';self.dest=self.root/'out';self.expected=hashlib.sha256(b'game').hexdigest()
    def tearDown(self):self.temp.cleanup()
    def archive(self,extra=(),data=b'game'):
        with zipfile.ZipFile(self.z,'w') as z:
            for n,d in [('Game/data.win',data),('Game/ZS_boot.mp4',b'b'),('Game/ZS_menu.mp4',b'm'),('Game/game.exe',b'no'),*extra]:z.writestr(n,d)
    def test_valid(self):
        self.archive();import_game(self.z,self.dest,self.expected);self.assertEqual((self.dest/'data.win').read_bytes(),b'game');self.assertFalse((self.dest/'game.exe').exists())
    def test_traversal(self):
        self.archive([('../escape',b'x')]);self.assertRaises(ValueError,import_game,self.z,self.dest,self.expected);self.assertFalse(self.dest.exists())
    def test_wrong_version(self):
        self.archive(data=b'wrong');self.assertRaises(ValueError,import_game,self.z,self.dest,self.expected);self.assertFalse(self.dest.exists())
    def test_existing(self):
        self.archive();self.dest.mkdir();self.assertRaises(ValueError,import_game,self.z,self.dest,self.expected)
    def test_multiple_data(self):
        self.archive([('Other/data.win',b'x')]);self.assertRaises(ValueError,import_game,self.z,self.dest,self.expected)
if __name__=='__main__':unittest.main()
