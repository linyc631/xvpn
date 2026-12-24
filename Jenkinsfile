pipeline {
    agent { label 'xvpn-builder' }

    options {
        skipDefaultCheckout()
        disableConcurrentBuilds()
        disableRestartFromStage()
        timeout(time: 60, unit: 'MINUTES')
        buildDiscarder(logRotator(numToKeepStr: '20'))
    }

    parameters {
        booleanParam(name: 'DEPLOY', defaultValue: false,
                     description: '构建成功后更新生产服务器并重建三个容器，仅限 master')
    }

    environment {
        SERVER = '64.83.11.41'
    }

    stages {
        stage('检出代码') {
            steps {
                deleteDir()
                script {
                    def revision = checkout scm
                    def branch = env.BRANCH_NAME ?: revision.GIT_BRANCH
                    if (params.DEPLOY && !(branch in ['master', 'origin/master'])) {
                        error('仅允许从 master 部署，请检查 Jenkins 的 SCM 分支配置')
                    }
                }
            }
        }

        stage('构建与测试') {
            steps {
                sh 'sh deploy/build.sh'
            }
        }

        stage('打包与归档') {
            steps {
                sh 'python3 deploy/package.py'
                archiveArtifacts artifacts: 'xvpn-linux-amd64.tar.gz', fingerprint: true
            }
        }

        stage('部署生产环境') {
            when { expression { params.DEPLOY } }
            steps {
                withCredentials([
                    sshUserPrivateKey(credentialsId: 'xvpn-deploy-ssh', keyFileVariable: 'SSH_KEY'),
                    file(credentialsId: 'xvpn-known-hosts', variable: 'KNOWN_HOSTS')
                ]) {
                    sh '''
                        set +x
                        sh deploy/upload.sh -F /dev/null -i "$SSH_KEY" \\
                            -o BatchMode=yes -o IdentitiesOnly=yes -o ConnectTimeout=15 \\
                            -o StrictHostKeyChecking=yes -o GlobalKnownHostsFile=/dev/null \\
                            -o "UserKnownHostsFile=\\"$KNOWN_HOSTS\\""
                    '''
                }
            }
        }

        stage('验证线上服务') {
            when { expression { params.DEPLOY } }
            steps {
                retry(12) {
                    sleep time: 5, unit: 'SECONDS'
                    sh '''
                        curl -fsS --max-time 10 "https://$SERVER/" | cmp - web/dist/index.html
                        status=$(curl -sS --max-time 10 -o /dev/null -w '%{http_code}' "https://$SERVER/api/summary")
                        test "$status" = 401
                    '''
                }
            }
        }
    }
}
