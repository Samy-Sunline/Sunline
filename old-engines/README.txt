Darner and CNF, out of Sunline since 2026-12-16 while their sources (tyr0nsur/Darner, gamingwithhomie/larp) are offline.
Their setup scripts and patches are kept here, to bring them back if they return.

workflows\ holds the GitHub Actions that built and staged those engines' releases. They no longer run: a release is now
made from the engine built and tried on the maker's own PC.

The launcher's own part for them (their settings, starts and fixes page) left it in build 31: it is in the history of
source\src, up to the commit "Build 31: Sunline Engine 5.0 as the main engine beside 4.0".
setup\lab.bat and lab.ps1 are the performance lab, which played Darner only.
