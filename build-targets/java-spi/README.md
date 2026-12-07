# Java SPI 开发夹具

仅运行由本目录代码构建的可信 JAR/ZIP。运行需要 JDK 21、Python 3、固定 Java CSL v15.1 的 Common/src/main/java，以及 Minecraft Java 26.3 的 Authlib、Guava、Commons Lang 库目录。使用 run_worker.py 的 --java-source、--libraries 和 --output 指定位置。生成的归档属于测试产物。Worker 与 Horizon 生产 Resolver 的接入及权限隔离仍待实现。