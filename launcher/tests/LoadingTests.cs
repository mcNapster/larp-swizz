// larp's progress bar as the loading screen reads it (Loading.cs, PrecompileProgress). Run from
// RecommendedTests.Main by scripts\test-launcher.ps1.
using System;

namespace Larp
{
    static class LoadingTests
    {
        static int fails;

        static void Check(bool ok, string what)
        {
            if (ok) return;
            fails++;
            Console.WriteLine("FAIL " + what);
        }

        public static int Run()
        {
            // The pipelines bar as larp writes it (crates\larp-gpu\src\pipeline\precompile.rs: line() and the
            // counts added to it), with the spaces it ends in.
            PrecompileProgress p = PrecompileProgress.Parse("pipelines [#######.......................] 50/200  12/s  ETA 1:02:05  compiled 3, from cache 47   ");
            Check(p != null && p.What == "pipelines" && p.Done == 50 && p.Total == 200 && p.Rate == 12, "pipelines bar read");
            Check(p != null && p.Left == 3725 && p.Compiled == 3 && p.Cached == 47, "its time left and counts read");
            Check(p != null && Math.Abs(p.Share - 0.25) < 1e-9, "a quarter done");
            // The shaders bar has no counts; an empty list is all done.
            p = PrecompileProgress.Parse("shaders   [##############################] 0/0  0/s  ETA 0:00:00   ");
            Check(p != null && p.What == "shaders" && p.Compiled == -1 && p.Share == 1.0, "shaders bar read, nothing to do is done");
            // What else larp says is not a bar.
            Check(PrecompileProgress.Parse("precompile: 1204 shader containers in 4 paths") == null, "a line of words is not a bar");
            Check(PrecompileProgress.Parse("pipelines [####") == null && PrecompileProgress.Parse(null) == null, "half a bar is not a bar");
            Check(PrecompileProgress.LeftText(45) == "under a minute left" && PrecompileProgress.LeftText(61) == "about 2 min left"
                && PrecompileProgress.LeftText(3725) == "about 1 h 3 min left", "time left in words");
            return fails;
        }
    }
}
